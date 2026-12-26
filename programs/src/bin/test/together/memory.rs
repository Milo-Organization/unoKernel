//! Memory that threads and programs share, and what happens without a right to it.

use super::{number_at, use_while};
use crate::{start, try_call};
use core::arch::asm;
use core::sync::atomic::{AtomicU32, Ordering};
use uno::channels::SharedMemory;
use uno::sync::{wait_on, wake};
use uno::{Ending, Error, PAGE_SIZE, abi, call, threads};

pub(super) fn test_protection() {
    let page = uno::allocate(1).expect("there is memory");
    // Machine code for: return 42.
    page[..6].copy_from_slice(&[0xB8, 42, 0, 0, 0, 0xC3]);
    let address = page.as_mut_ptr() as u64;
    let protect = |address, pages, access| try_call(abi::PROTECT, [address, pages, access, 0]);
    assert_eq!(protect(address, 1, abi::access::RUN), Ok(0));
    // SAFETY: this is a whole function.
    let function: extern "C" fn() -> u32 = unsafe { core::mem::transmute(address) };
    assert_eq!(function(), 42);
    let result = try_call(abi::GET_FOLDER, [address, 100, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    assert_eq!(protect(address, 1, abi::access::NOTHING), Ok(0));
    let result = try_call(abi::WRITE, [address, 1, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    assert_eq!(protect(address, 1, abi::access::WRITE), Ok(0));
    assert_eq!(page[1], 42);
    page[1] = 43;

    assert_eq!(protect(address, 1, 4), Err(Error::BadArgument));
    assert_eq!(protect(address, 0, 1), Err(Error::BadArgument));
    assert_eq!(protect(address + 1, 1, 1), Err(Error::BadArgument));
    let code = test_protection as *const () as u64 & !0xFFF;
    assert_eq!(protect(code, 1, abi::access::WRITE), Err(Error::BadAddress));
    assert_eq!(try_call(abi::RELEASE, [address, 1, 0, 0]), Ok(0));
}

pub(super) fn test_shared_memory() {
    let memory = SharedMemory::new(700).expect("there is memory");
    assert_eq!(memory.len(), 700 * PAGE_SIZE);
    let last = memory.len() / 8 - 1;
    assert_eq!(number_at(&memory, last).load(Ordering::Relaxed), 0);
    number_at(&memory, 0).store(123, Ordering::Relaxed);
    // Another program changes it, and wakes this one.
    let other = start(&alloc::format!("shared {}", memory.secret()));
    // SAFETY: this is the number that the other program changes.
    let signal = unsafe { &*memory.as_ptr().add(16).cast::<AtomicU32>() };
    while signal.load(Ordering::SeqCst) == 0 {
        assert_eq!(wait_on(signal, 0, 5000), Ok(()));
    }
    assert_eq!(number_at(&memory, 1).load(Ordering::Relaxed), 124);
    assert_eq!(number_at(&memory, last).load(Ordering::Relaxed), 5);
    assert_eq!(other.wait(), Ok(Ending::Exited(0)));

    // It can be there twice, and stays as long as one of them does.
    let again = SharedMemory::attach(memory.secret()).expect("it is there");
    assert_ne!(again.as_ptr(), memory.as_ptr());
    let secret = memory.secret();
    let address = memory.as_ptr() as u64;
    for call in [abi::RELEASE, abi::PROTECT] {
        let result = try_call(call, [address, 1, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress));
    }
    drop(memory);
    assert_eq!(number_at(&again, 1).load(Ordering::Relaxed), 124);
    let result = try_call(abi::WRITE, [address, 1, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    drop(again);
    let result = SharedMemory::attach(secret).err();
    assert_eq!(result, Some(Error::NotFound));

    let (_, before) = uno::memory();
    for pages in [1, 511, 512, 513, 2000] {
        drop(SharedMemory::new(pages).expect("there is memory"));
    }
    let (_, after) = uno::memory();
    assert!(before.saturating_sub(after) < 1 << 20);
}

/// What the other program in `test_shared_memory` does.
pub fn use_shared(secret: &str) {
    let secret = secret.parse().expect("this is a number");
    let memory = SharedMemory::attach(secret).expect("it is there");
    let value = number_at(&memory, 0).load(Ordering::Relaxed);
    number_at(&memory, 1).store(value + 1, Ordering::Relaxed);
    number_at(&memory, memory.len() / 8 - 1).store(5, Ordering::Relaxed);
    uno::sleep(20);
    // SAFETY: as in `test_shared_memory`.
    let signal = unsafe { &*memory.as_ptr().add(16).cast::<AtomicU32>() };
    signal.store(1, Ordering::SeqCst);
    wake(signal, 1);
}

pub fn use_released_memory() {
    let page = uno::allocate(1).expect("there is memory").as_ptr() as u64;
    // SAFETY: the thread should not get to use it any more.
    use_while(page, || unsafe {
        call(abi::RELEASE, [page, 1, 0, 0]).expect("it is ours");
    });
}

pub fn use_detached_memory() {
    let memory = SharedMemory::new(1).expect("there is memory");
    use_while(memory.as_ptr() as u64, || drop(memory));
}

/// Checks that threads do not change each other's biggest registers, if the
/// processor has them.
pub(super) fn test_vectors() {
    use core::arch::x86_64::__cpuid;
    const AVX_AND_KERNEL: u32 = 1 << 28 | 1 << 27;

    if __cpuid(1).ecx & AVX_AND_KERNEL != AVX_AND_KERNEL {
        return;
    }
    let all = [1u64, 2, 3, 4].map(|number| {
        threads::start(move || {
            for round in 0..20 {
                let value = [number, number << 20, !number, round];
                let mut result = [0u64; 4];
                // SAFETY: the processor and the kernel support these.
                unsafe {
                    asm!(
                        "vmovdqu ymm7, [{value}]",
                        "syscall", // others run in the meantime
                        "vmovdqu [{result}], ymm7",
                        "vzeroupper",
                        value = in(reg) &raw const value,
                        result = in(reg) &raw mut result,
                        inout("rax") abi::SLEEP => _,
                        in("rdi") 1,
                        out("rcx") _, out("r11") _, out("ymm7") _,
                    );
                }
                assert_eq!(result, value);
            }
        })
        .expect("there is room")
    });
    all.into_iter().for_each(threads::Thread::wait);
}
