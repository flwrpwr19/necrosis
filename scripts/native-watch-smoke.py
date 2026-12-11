"""Exercise live reload in a real native preview with a temporary source file."""

from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
from http.client import HTTPConnection
from urllib.parse import urlsplit


def save_source(source, text):
    # Model an editor's atomic save so polling cannot observe a truncated file.
    staged = source.with_suffix(".tmp")
    staged.write_text(text)
    staged.replace(source)


def expect(process, log, message):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline and process.poll() is None:
        output = log.read_text()
        if message in output:
            return output
        time.sleep(0.05)
    raise RuntimeError(f"Missing native preview message {message!r}\n{log.read_text()}")


def check(binary):
    with tempfile.TemporaryDirectory(prefix="necrosis-native-watch-") as temporary:
        directory = Path(temporary)
        source = directory / "app.nc"
        log = directory / "preview.log"
        source.write_text('surface View(count: pulse[int]) { Text("Initial: {count}") }')
        with log.open("w") as output:
            process = subprocess.Popen(
                [
                    binary, "preview", str(source), "--native", "--surface", "View",
                    "--pulse", "count=9", "--no-color",
                ],
                stdout=output,
                stderr=output,
            )
            try:
                expect(process, log, "Native preview ready")
                save_source(source, "surface View {")
                expect(process, log, "E003")
                save_source(source, 'surface View(count: pulse[int]) { Text("Recovered: {count}") }')
                expect(process, log, "Native preview reloaded")
                save_source(source, 'surface View(count: pulse[bool]) { Text("New type: {count}") }')
                expect(process, log, "Native preview reset pulses after a type change: count")
            finally:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
    print("Native preview recovered from an invalid edit and reset a changed pulse type.")


def expect_page(url, message):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        address = urlsplit(url)
        connection = HTTPConnection(address.hostname, address.port, timeout=2)
        try:
            connection.request("GET", "/")
            with connection.getresponse() as response:
                page = response.read().decode("utf-8")
        finally:
            connection.close()
        if message in page:
            return
        time.sleep(0.05)
    raise RuntimeError(f"Missing {message!r} from combined preview page")


def expect_event(response, expected):
    fields = []
    while True:
        line = response.readline()
        if not line:
            raise RuntimeError("Preview event stream closed")
        if line in (b"\n", b"\r\n"):
            if fields:
                break
        elif not line.startswith(b":"):
            fields.append(line.strip())
    assert f"event: {expected}".encode() in fields, fields


def check_combined(binary):
    demo = Path(__file__).resolve().parent.parent / "demo" / "phase5-dual.nc"
    original = demo.read_text()
    with tempfile.TemporaryDirectory(prefix="necrosis-dual-watch-") as temporary:
        directory = Path(temporary)
        source = directory / "app.nc"
        log = directory / "preview.log"
        source.write_text(original)
        with log.open("w") as output:
            process = subprocess.Popen(
                [
                    binary, "preview", str(source), "--native", "--web", "--surface",
                    "PreviewCounter", "--port", "0", "--no-open", "--no-color",
                ],
                stdout=output,
                stderr=output,
            )
            try:
                text = expect(process, log, "Native preview ready")
                address = re.search(r"specimen available at (http://127[.]0[.]0[.]1:[0-9]+)", text)
                if address is None:
                    text = expect(process, log, "specimen available at")
                    address = re.search(r"specimen available at (http://127[.]0[.]0[.]1:[0-9]+)", text)
                assert address is not None, text
                url = address.group(1)
                expect_page(url, "Count:")
                address = urlsplit(url)
                events = HTTPConnection(address.hostname, address.port, timeout=10)
                try:
                    events.request("GET", "/__necrosis/events")
                    with events.getresponse() as response:
                        assert response.status == 200
                        expect_event(response, "specimen")
                        save_source(source, "surface PreviewCounter {")
                        expect(process, log, "E003")
                        expect_event(response, "lesion")
                        expect_page(url, "Count:")
                        save_source(source, original.replace("Count:", "Updated count:"))
                        expect(process, log, "Native preview reloaded")
                        expect_event(response, "specimen")
                        expect_page(url, "Updated count:")
                except (AssertionError, OSError, RuntimeError) as error:
                    raise RuntimeError(f"Combined preview failed:\n{log.read_text()}") from error
                finally:
                    events.close()
            finally:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
    print("Both native and web previews recovered from a failed edit.")


if __name__ == "__main__":
    check(sys.argv[1])
    check_combined(sys.argv[1])
