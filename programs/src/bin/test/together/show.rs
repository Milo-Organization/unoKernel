//! Drawing, windows and the screen.

use alloc::vec::Vec;
use uno::Error;
use uno::channels::{Offer, SharedMemory};
use uno::screen;

/// Draws at, around and far from every edge. Only what is inside may change.
pub(super) fn test_drawing() {
    use uno::drawing::{Area, Canvas};
    use uno::widgets::{TextField, draw_button};

    const EDGE: u32 = 0xDEAD_BEEF;
    const FAR: i32 = i32::MAX;
    // The canvas only gets the middle of these.
    let mut pixels = alloc::vec![EDGE; 40 * 30 + 200];
    let mut other = [1u32; 20 * 20];
    for x in [-FAR, -50, -19, 0, 10, 39, 40, 41, 500, FAR - 40] {
        for y in [-FAR, -50, -19, 0, 10, 29, 30, 31, 500, FAR - 40] {
            for size in [0, 1, 20] {
                let mut canvas = Canvas::new(&mut pixels[100..1300], 40, 30);
                let area = Area::new(x, y, size, size);
                canvas.fill(area, 1);
                canvas.shade(area, 2, 100);
                canvas.fade(area, 3, 4);
                canvas.frame(area, 5);
                canvas.fill_round(area, 6, 6);
                canvas.copy(area, &other, 20);
                canvas.text(x, y, "ab\u{e9}", 7);
                canvas.text_in(area, "a long text", 8);
                draw_button(&mut canvas, area, "ok", true);
                TextField::new("some text").draw(&mut canvas, area);
            }
        }
    }
    assert!(
        pixels[..100]
            .iter()
            .chain(&pixels[1300..])
            .all(|&pixel| pixel == EDGE)
    );

    let mut canvas = Canvas::new(&mut other, 20, 20);
    canvas.clip = Area::new(5, 5, 2, 2);
    canvas.fill(Area::new(-3, -3, 100, 100), 9);
    assert_eq!(other.iter().filter(|&&pixel| pixel == 9).count(), 4);
}

/// Stands in for the desktop, which is another program.
pub(super) fn test_windows() {
    use uno::color::Look;
    use uno::drawing::Area;
    use uno::windows::{self, CopiedText, Event, Request, Window};

    assert_eq!(Window::new("nobody", 10, 10).err(), Some(Error::NotFound));
    let offer = Offer::new(windows::NAME).expect("there is no desktop");
    let mut window = Window::new("a title", 100, 50).expect("there is one now");
    let channel = offer.accept(0).expect("it is waiting");
    let next = || {
        let mut bytes = [0; windows::REQUEST_SIZE];
        channel.receive_all(&mut bytes).expect("it is there");
        Request::from_bytes(&bytes).expect("this makes sense")
    };
    assert!(matches!(next(), Request::Title(title) if title.starts_with(b"a title\0")));
    let Request::Pixels {
        width: 100,
        height: 50,
        secret,
    } = next()
    else {
        panic!("this is no window");
    };
    let memory = SharedMemory::attach(secret).expect("it is shared");
    window.canvas().fill(Area::new(-5, 1, 6, 1), 0x0012_3456);
    window.show_all().expect("it is open");
    assert_eq!(next(), Request::Show(Area::new(0, 0, 100, 50)));
    // SAFETY: there are 5000 pixels, and nothing changes them now.
    let pixels = unsafe { core::slice::from_raw_parts(memory.as_ptr().cast::<u32>(), 5000) };
    let lit = pixels.iter().enumerate().filter(|&(_, &pixel)| pixel != 0);
    assert!(lit.eq([(100, &0x0012_3456)]));

    window.copy("some text").expect("there is memory");
    let Request::Copy { length, secret } = next() else {
        panic!("this is no text");
    };
    let mut buffer = [0; 20];
    let count = CopiedText::new(length, secret)
        .expect("it is shared")
        .read(&mut buffer);
    assert_eq!(&buffer[..count], b"some text");

    let key = screen::KeyEvent {
        code: 0x1E,
        is_pressed: true,
        held: screen::KeyEvent::SHIFT,
        character: 'A',
    };
    for event in [
        Event::Key(key),
        Event::Mouse {
            x: -4,
            y: 70_000,
            buttons: 5,
        },
        Event::Wheel(-3),
        Event::Resize {
            width: 640,
            height: 480,
        },
        Event::Focus(true),
        Event::Close,
        Event::Copied {
            length: 9,
            secret: u64::MAX - 1,
        },
        Event::Look(Look {
            seed: 0x70_97C8,
            is_dark: true,
        }),
    ] {
        channel.send_now(&event.to_bytes()).expect("there is room");
        assert_eq!(window.next_event(0), Ok(event));
    }
    drop(channel);
    assert_eq!(window.next_event(0), Err(Error::Disconnected));
    for (width, height) in [(0, 1), (1, 0), (windows::MAX_SIDE + 1, 1)] {
        assert_eq!(windows::pages_for(width, height), None);
    }
}

pub(super) fn test_screen() {
    let (width, height) = uno::screen_size();
    let pixels: Vec<u32> = (0..100 * 50u32).map(|i| i * 0x01_0305).collect();
    // The last ones are off the screen, partly or as a whole.
    let corner = (width - 10, height - 10);
    for place in [(0, 0), corner, (width, height), (u32::MAX, u32::MAX)] {
        assert_eq!(screen::draw(&pixels, 100, place, (100, 50)), Ok(()));
    }
    let result = screen::draw(&pixels, 100, (0, 0), (100, 51));
    assert_eq!(result, Err(Error::BadArgument));
    let result = screen::read_event_within(10);
    assert_eq!(result, Err(Error::TimedOut));
    uno::clear_screen();
}
