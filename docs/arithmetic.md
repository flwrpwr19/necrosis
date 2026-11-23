# Arithmetic and operators

Arithmetic operands must both be `int` or both be `float`. The checker
does not insert numeric conversions. `++` concatenates two strings or two
vectors with the same element type. Range expressions take integer endpoints
and can supply a loop or slice an array, vector, or slice.

The execution roadmap specifies an `E299 arithmetic overflow` diagnostic for
signed integer overflow in debug builds and two's-complement wrapping in
release builds. This policy applies when code generation is available. The
current checker validates operand types without executing arithmetic.
