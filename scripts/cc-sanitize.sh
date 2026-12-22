#!/bin/sh
# Compile the native runtime with AddressSanitizer and
# UndefinedBehaviorSanitizer. Every runtime object gets its own malloc block so
# that use after release is reported. Run with CC pointing at this file.
exec cc -DNECROSIS_DEBUG_ALLOC -fsanitize=address,undefined -fno-sanitize-recover=all -g "$@"
