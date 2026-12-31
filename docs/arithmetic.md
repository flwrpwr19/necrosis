# Arithmetic and operators

Arithmetic operands must both be `int` or both be `float`. The checker
does not insert numeric conversions; write `n.to_float()` or `x.to_int()`. `++` concatenates two strings or two
vectors with the same element type. Range expressions take integer endpoints
and can supply a loop or slice an array, vector, or slice.

The minimum signed integer, `-9223372036854775808`, is valid in expressions
and literal match patterns. Larger positive magnitudes produce a parse error.

Debug executables report `E299 arithmetic overflow` for signed integer
addition, subtraction, multiplication, negation, and division overflow.
`necrosis build --release` and `necrosis run --release` use two’s-complement
wrapping for these operations. Division by zero reports a runtime lesion in
both profiles. The checker validates operand types without executing the program.

## Bit operators

`&`, `|`, `^`, `<<`, and `>>` take two `int` operands and give an `int`.
`>>` keeps the sign. A shift uses only the low six bits of its right operand,
so `x << 64` equals `x`, and `x << -1` equals `x << 63`. No bit operator
reports overflow, in debug or release builds. There is no unary “not”
operator; write `x ^ -1`.

Operators bind in this order, loosest first. All of them group from the left
except `=`, which groups from the right.

1. `=`
2. `..`, `..=`
3. `||`
4. `&&`
5. `==`, `!=`
6. `<`, `>`, `<=`, `>=`
7. `|`
8. `^`
9. `&`
10. `<<`, `>>`
11. `+`, `-`, `++`
12. `*`, `/`, `%`

So `a & 1 == 0` means `(a & 1) == 0`. Between two operands `&` is this
operator; at the start of an operand it takes a reference, as in `f(&b)`.
