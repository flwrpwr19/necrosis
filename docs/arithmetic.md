# Arithmetic and operators

Arithmetic operands must both be `int` or both be `float`. The checker
does not insert numeric conversions. `++` concatenates two strings or two
vectors with the same element type. Range expressions take integer endpoints
and can supply a loop or slice an array, vector, or slice.

The minimum signed integer, `-9223372036854775808`, is valid in expressions
and literal match patterns. Larger positive magnitudes produce a parse error.

Debug executables report `E299 arithmetic overflow` for signed integer
addition, subtraction, multiplication, negation, and division overflow.
`necrosis build --release` and `necrosis run --release` use two’s-complement
wrapping for these operations. Division by zero reports a runtime lesion in
both profiles. The checker validates operand types without executing the program.
