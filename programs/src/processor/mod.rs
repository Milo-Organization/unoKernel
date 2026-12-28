//! What the processor can do faster than the code that the compiler makes.
//!
//! Programs are built without vector registers and without the processor's own
//! numbers with a point, so that the kernel can use the same target. The processor has
//! both anyway, and the kernel keeps these registers for every thread. As the
//! compiler never touches them, the assembly in here can use them freely.

mod floats;
mod memory;
pub mod rows;
