"""Assembly for macOS on x64 from an object file for Linux on x64.

Rosetta runs programs for macOS on x64, but not those for Linux. Both systems call
functions in the same way, so the code of an object can move from one to the other. The
bytes stay as they are, except where the linker fills in an address.
"""

import struct

SHARED = 0xFFF2
CODE, CONSTANTS, FIXES, SYMBOLS, NAMES = 1, 2, 3, 4, 5
DISTANCE, CALL_DISTANCE, ENTRY_DISTANCE = 2, 4, 9
CALL, JUMP = 0xE8, 0xE9
# What macOS calls something of the C library that has another name on Linux, and what stands
# below for something that is different there.
MAC_NAMES = {
    "__close": "__close_nocancel",
    "__open": "linux_open",
    "__poll": "__poll_nocancel",
    "__read": "__read_nocancel",
    "__write": "__write_nocancel",
    "stdin": "__stdinp",
    "stdout": "__stdoutp",
    "strerror": "linux_strerror",
}
# Some errors have another number on each system, and the program knows those of Linux: `EAGAIN`
# is 35 here and 11 there, and `EILSEQ` is 92 here and 84 there. Each number changes places with
# the other one of its pair, so that `strerror` finds the text for each error of macOS again.
OTHER_NUMBER = """
other_number:
movl $11, %eax
cmpl $35, %edi
je 1f
movl $35, %eax
cmpl $11, %edi
je 1f
movl $84, %eax
cmpl $92, %edi
je 1f
movl $92, %eax
cmpl $84, %edi
je 1f
movl %edi, %eax
1:
retq
"""
# The code for a symbol that macOS does not have, if the program has it.
STAND_INS = {
    # The program gets the address of a copy with the other number, and only reads it.
    "___errno_location": """
___errno_location:
pushq %rbp
movq %rsp, %rbp
callq ___error
movl (%rax), %edi
callq other_number
movl %eax, error_number(%rip)
leaq error_number(%rip), %rax
popq %rbp
retq
.zerofill __DATA,__bss,error_number,4,2
.text
""",
    "_linux_strerror": """
_linux_strerror:
pushq %rbp
movq %rsp, %rbp
callq other_number
movl %eax, %edi
popq %rbp
jmp _strerror
""",
    # `O_WRONLY | O_CREAT | O_TRUNC` is 577 on Linux and 1537 here.
    "_linux_open": """
_linux_open:
cmpl $577, %esi
jne 1f
movl $1537, %esi
1:
jmp ___open_nocancel
""",
}
REGISTERS = "rax rcx rdx rbx rsp rbp rsi rdi r8 r9 r10 r11 r12 r13 r14 r15".split()


def assembly(elf):
    assert elf[:4] == b"\x7fELF" and struct.unpack_from("<HH", elf, 16) == (1, 62)
    table, = struct.unpack_from("<Q", elf, 40)

    def content(number):
        start, size = struct.unpack_from("<QQ", elf, table + number * 64 + 24)
        return elf[start:start + size]

    names = content(NAMES)
    symbols = []
    lines = []
    for name, info, _, section, place, size in struct.iter_unpack("<IBBHQQ", content(SYMBOLS)):
        text = names[name:names.index(0, name)].decode()
        text = MAC_NAMES.get(text, text)
        # The linker of macOS drops names with this letter.
        symbols.append((("L_" if section == CONSTANTS else "_") + text, info >> 4, section, place))
        if section == SHARED:
            assert place == 16
            lines.append(f".comm _{text},{size},4")
    for section, title in ((CODE, ".text"), (CONSTANTS, ".section __TEXT,__const")):
        code = content(section)
        lines += [title, ".p2align 4"]
        marks = {}
        for name, is_global, home, place in symbols:
            if home == section:
                marks.setdefault(place, []).extend([f".globl {name}"] * is_global + [f"{name}:"])
        # What an instruction is instead of its bytes, with its start and end.
        instructions = {}
        for place, info, addend in struct.iter_unpack("<QQq", content(FIXES) if section == CODE else b""):
            name, kind = symbols[info >> 32][0], info & 0xFFFFFFFF
            if kind == CALL_DISTANCE:
                assert addend == -4 and code[place - 1] in (CALL, JUMP)
                instructions[place - 1] = (place + 4, f"{'callq' if code[place - 1] == CALL else 'jmp'} {name}")
            else:
                prefix, load, field = code[place - 3:place]
                assert prefix in (0x48, 0x4C) and field & 0xC7 == 5
                register = REGISTERS[(prefix & 4) * 2 + (field >> 3)]
                if kind == ENTRY_DISTANCE:
                    assert load == 0x8B and addend == -4
                    instructions[place - 3] = (place + 4, f"movq {name}@GOTPCREL(%rip), %{register}")
                else:
                    assert kind == DISTANCE and load == 0x8D
                    instructions[place - 3] = (place + 4, f"leaq {name}+{addend + 4}(%rip), %{register}")
        at = 0
        for stop in sorted({*marks, *instructions, len(code)}):
            for start in range(at, stop, 32):
                lines.append(".byte " + ",".join(map(str, code[start:min(start + 32, stop)])))
            at = max(at, stop)
            lines += marks.get(stop, [])
            if stop in instructions:
                at, text = instructions[stop]
                lines.append(text)
    needed = [code for name, code in STAND_INS.items() if any(symbol == name for symbol, *_ in symbols)]
    return "\n".join([*lines, ".text", OTHER_NUMBER, *needed])
