//! Numbers with a point, by the processor.
//!
//! The compiler calls a function for every sum, and these take the place of the
//! ones in `compiler_builtins`, which do it with whole numbers. The results are
//! the same, bit by bit, except for which "not a number" comes out.
//!
//! They get and return the bits of a number in ordinary registers.

use core::arch::global_asm;

/// `name(a, b)`, made by one instruction. Registers and moves are those for 64
/// or for 32 bits.
macro_rules! both {
    ($name:literal, $move:literal, $a:literal, $b:literal, $result:literal, $work:literal) => {
        global_asm!(
            concat!(".section .text.", $name, ", \"ax\""),
            ".balign 16",
            concat!(".global ", $name),
            concat!(".type ", $name, ", @function"),
            concat!($name, ":"),
            concat!($move, " xmm0, ", $a),
            concat!($move, " xmm1, ", $b),
            concat!($work, " xmm0, xmm1"),
            concat!($move, " ", $result, ", xmm0"),
            "ret",
            concat!(".size ", $name, ", . - ", $name),
            ".text",
        );
    };
}

both!("__adddf3", "movq", "rdi", "rsi", "rax", "addsd");
both!("__subdf3", "movq", "rdi", "rsi", "rax", "subsd");
both!("__muldf3", "movq", "rdi", "rsi", "rax", "mulsd");
both!("__divdf3", "movq", "rdi", "rsi", "rax", "divsd");
both!("__addsf3", "movd", "edi", "esi", "eax", "addss");
both!("__subsf3", "movd", "edi", "esi", "eax", "subss");
both!("__mulsf3", "movd", "edi", "esi", "eax", "mulss");
both!("__divsf3", "movd", "edi", "esi", "eax", "divss");

/// `name(a)`, made by some instructions that turn what is in the first line's
/// register into the result.
macro_rules! one {
    ($name:literal, $($line:expr),+) => {
        global_asm!(
            concat!(".section .text.", $name, ", \"ax\""),
            ".balign 16",
            concat!(".global ", $name),
            concat!(".type ", $name, ", @function"),
            concat!($name, ":"),
            $($line,)+
            "ret",
            concat!(".size ", $name, ", . - ", $name),
            ".text",
        );
    };
}

one!(
    "sqrt",
    "movq xmm0, rdi",
    "sqrtsd xmm0, xmm0",
    "movq rax, xmm0"
);
one!(
    "sqrtf",
    "movd xmm0, edi",
    "sqrtss xmm0, xmm0",
    "movd eax, xmm0"
);
one!(
    "__extendsfdf2",
    "movd xmm0, edi",
    "cvtss2sd xmm0, xmm0",
    "movq rax, xmm0"
);
one!(
    "__truncdfsf2",
    "movq xmm0, rdi",
    "cvtsd2ss xmm0, xmm0",
    "movd eax, xmm0"
);
one!(
    "__floatsidf",
    "pxor xmm0, xmm0",
    "cvtsi2sd xmm0, edi",
    "movq rax, xmm0"
);
one!(
    "__floatdidf",
    "pxor xmm0, xmm0",
    "cvtsi2sd xmm0, rdi",
    "movq rax, xmm0"
);
one!(
    "__floatsisf",
    "pxor xmm0, xmm0",
    "cvtsi2ss xmm0, edi",
    "movd eax, xmm0"
);
one!(
    "__floatdisf",
    "pxor xmm0, xmm0",
    "cvtsi2ss xmm0, rdi",
    "movd eax, xmm0"
);
one!(
    "__floatunsidf",
    "mov edi, edi",
    "pxor xmm0, xmm0",
    "cvtsi2sd xmm0, rdi",
    "movq rax, xmm0"
);
one!(
    "__floatunsisf",
    "mov edi, edi",
    "pxor xmm0, xmm0",
    "cvtsi2ss xmm0, rdi",
    "movd eax, xmm0"
);

// Comparing gives a number below, at or above zero. If one of the two is not a
// number, the first kind has to say "above", and the second kind "below".
macro_rules! compare {
    ($name:literal, $others:tt, $move:literal, $a:literal, $b:literal, $work:literal, above) => {
        compare!(@ $name, $others, $move, $a, $b, concat!($work, " xmm1, xmm0"), "sub eax, ecx");
    };
    ($name:literal, $others:tt, $move:literal, $a:literal, $b:literal, $work:literal, below) => {
        compare!(@ $name, $others, $move, $a, $b, concat!($work, " xmm0, xmm1"), "sub ecx, eax", "mov eax, ecx");
    };
    (@ $name:literal, [$($other:literal),*], $move:literal, $a:literal, $b:literal, $work:expr, $($end:literal),+) => {
        global_asm!(
            concat!(".section .text.", $name, ", \"ax\""),
            ".balign 16",
            $(concat!(".global ", $other), concat!(".type ", $other, ", @function"), concat!($other, ":"),)*
            concat!(".global ", $name),
            concat!(".type ", $name, ", @function"),
            concat!($name, ":"),
            concat!($move, " xmm0, ", $a),
            concat!($move, " xmm1, ", $b),
            "xor eax, eax",
            "xor ecx, ecx",
            $work,
            "setb al",
            "seta cl",
            $($end,)+
            "ret",
            ".text",
        );
    };
}

compare!(
    "__ledf2",
    ["__ltdf2", "__eqdf2", "__nedf2", "__cmpdf2"],
    "movq",
    "rdi",
    "rsi",
    "ucomisd",
    above
);
compare!(
    "__gedf2",
    ["__gtdf2"],
    "movq",
    "rdi",
    "rsi",
    "ucomisd",
    below
);
compare!(
    "__lesf2",
    ["__ltsf2", "__eqsf2", "__nesf2", "__cmpsf2"],
    "movd",
    "edi",
    "esi",
    "ucomiss",
    above
);
compare!(
    "__gesf2",
    ["__gtsf2"],
    "movd",
    "edi",
    "esi",
    "ucomiss",
    below
);

one!(
    "__unorddf2",
    "movq xmm0, rdi",
    "movq xmm1, rsi",
    "xor eax, eax",
    "ucomisd xmm0, xmm1",
    "setp al"
);
one!(
    "__unordsf2",
    "movd xmm0, edi",
    "movd xmm1, esi",
    "xor eax, eax",
    "ucomiss xmm0, xmm1",
    "setp al"
);

// To whole numbers, without what is behind the point. What does not fit gives the
// nearest number that does, and what is not a number gives zero. The processor says
// for all of these that it is the lowest number, which nearly nobody asks for.
macro_rules! whole {
    ($name:literal, $move:literal, $from:literal, $turn:literal, $compare:literal, $to:literal, $low:literal, $high:literal) => {
        one!(
            $name,
            concat!($move, " xmm0, ", $from),
            concat!($turn, " ", $to, ", xmm0"),
            concat!("cmp ", $to, ", 1"), // runs over only for the lowest number
            "jno 9f",
            "pxor xmm1, xmm1",
            "xor ecx, ecx",
            concat!($compare, " xmm0, xmm1"),
            concat!("cmovp ", $to, ", ", $low),
            "jbe 9f",
            concat!("mov ", $to, ", ", $high),
            "9:"
        );
    };
}

whole!(
    "__fixdfsi",
    "movq",
    "rdi",
    "cvttsd2si",
    "ucomisd",
    "eax",
    "ecx",
    "0x7FFFFFFF"
);
whole!(
    "__fixdfdi",
    "movq",
    "rdi",
    "cvttsd2si",
    "ucomisd",
    "rax",
    "rcx",
    "0x7FFFFFFFFFFFFFFF"
);
whole!(
    "__fixsfsi",
    "movd",
    "edi",
    "cvttss2si",
    "ucomiss",
    "eax",
    "ecx",
    "0x7FFFFFFF"
);
whole!(
    "__fixsfdi",
    "movd",
    "edi",
    "cvttss2si",
    "ucomiss",
    "rax",
    "rcx",
    "0x7FFFFFFFFFFFFFFF"
);

one!(
    "__floatundidf",
    "pxor xmm0, xmm0",
    "test rdi, rdi",
    "js 8f",
    "cvtsi2sd xmm0, rdi",
    "movq rax, xmm0",
    "ret",
    // Half of it, where the last bit stays set if any was, and then twice that.
    "8:",
    "mov rax, rdi",
    "shr rax, 1",
    "and edi, 1",
    "or rax, rdi",
    "cvtsi2sd xmm0, rax",
    "addsd xmm0, xmm0",
    "movq rax, xmm0"
);

// Without a sign, all 32 bits are in the lower half of a number with one.
macro_rules! whole_unsigned {
    ($name:literal, $move:literal, $from:literal, $turn:literal, $compare:literal) => {
        one!(
            $name,
            concat!($move, " xmm0, ", $from),
            concat!($turn, " rax, xmm0"),
            "mov ecx, eax",
            "cmp rcx, rax",
            "je 9f",
            "pxor xmm1, xmm1",
            "xor eax, eax",
            concat!($compare, " xmm0, xmm1"),
            "jbe 9f",
            "mov eax, 0xFFFFFFFF",
            "9:"
        );
    };
}

whole_unsigned!("__fixunsdfsi", "movq", "rdi", "cvttsd2si", "ucomisd");
whole_unsigned!("__fixunssfsi", "movd", "edi", "cvttss2si", "ucomiss");

// To the whole number below, above, or towards zero. From 2^52 on, all are whole.
macro_rules! round {
    ($name:literal, $($change:literal),*) => {
        one!(
            $name,
            "mov rax, rdi",
            "mov rcx, rdi",
            "btr rcx, 63",
            "mov rdx, 0x4330000000000000",
            "cmp rcx, rdx",
            "jae 9f",
            "movq xmm0, rdi",
            "cvttsd2si rcx, xmm0",
            "pxor xmm1, xmm1",
            "cvtsi2sd xmm1, rcx",
            $($change,)*
            // Zero keeps the sign that the number had.
            "movq rcx, xmm1",
            "shr rax, 63",
            "shl rax, 63",
            "or rax, rcx",
            "9:"
        );
    };
}

round!("trunc",);
round!(
    "floor",
    "ucomisd xmm1, xmm0",
    "jbe 8f",
    "dec rcx",
    "cvtsi2sd xmm1, rcx",
    "8:"
);
round!(
    "ceil",
    "ucomisd xmm0, xmm1",
    "jbe 8f",
    "inc rcx",
    "cvtsi2sd xmm1, rcx",
    "8:"
);
