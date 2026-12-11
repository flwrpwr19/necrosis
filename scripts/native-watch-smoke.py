"""Exercise live reload in a real native preview with a temporary source file."""

from pathlib import Path
import subprocess
import sys
import tempfile
import time


def expect(process, log, message):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline and process.poll() is None:
        if message in log.read_text():
            return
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
                source.write_text("surface View {")
                expect(process, log, "E003")
                source.write_text('surface View(count: pulse[int]) { Text("Recovered: {count}") }')
                expect(process, log, "Native preview reloaded")
                source.write_text('surface View(count: pulse[bool]) { Text("New type: {count}") }')
                expect(process, log, "Native preview reset pulses after a type change: count")
            finally:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
    print("Native preview recovered from an invalid edit and reset a changed pulse type.")


if __name__ == "__main__":
    check(sys.argv[1])
