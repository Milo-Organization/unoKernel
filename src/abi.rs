//! What the kernel and programs agree on. Both of them compile this file.
//!
//! A program makes a system call with the `syscall` instruction. The number of
//! the call goes in `rax`, and its arguments in `rdi`, `rsi`, `rdx` and `r10`.
//! The result comes back in `rax`, where a negative number is an `Error`. The
//! CPU overwrites `rcx` and `r11`, and all other registers stay as they are.
//!
//! A program starts at its entry point with the address of its argument in
//! `rdi`, and the length of that in `rsi`. Its stack is set up as if the entry
//! point had been called like any other function.

/// Ends the program, with all of its threads. Takes a code, where 0 stands for success.
pub const EXIT: u64 = 0;
/// Shows text. Takes the address and length of UTF-8 text, and returns how much
/// of it was shown, which can be less than all of it.
pub const WRITE: u64 = 1;
/// Waits for a key. Takes the longest time to wait in milliseconds, or
/// `FOREVER`. Returns a character, where 8 is Backspace and 10 is Enter.
pub const READ_KEY: u64 = 2;
/// Clears the screen. After `DRAW`, this shows text again.
pub const CLEAR: u64 = 3;
/// Returns how long the kernel has been running, in milliseconds.
pub const UPTIME: u64 = 4;
/// Returns the time on the device's clock, in seconds since the start of 1970.
/// The device does not say which time zone that is in, see `CLOCK_SHIFT`.
pub const TIME: u64 = 5;
/// Waits. Takes a number of milliseconds.
pub const SLEEP: u64 = 6;
/// Adds memory, filled with zeros. Takes a number of pages, and returns the
/// address of the first one. The memory is the program's until it ends, or until
/// it uses `RELEASE`.
pub const ALLOCATE: u64 = 7;
/// Starts another program. Takes the address and length of its name, then of an
/// argument to give to it. Returns a number for the new program.
///
/// A name with a slash is the path of a file. Otherwise it is a program that came
/// with the system, or a file in the folder `/programs`.
pub const START: u64 = 8;
/// Waits for a program that this one started. Takes its number, and returns how
/// it ended, which `Ending` can decode. It gets the keyboard for that time.
pub const WAIT: u64 = 9;
/// Stops a program. Takes its number. Root may stop all of them. Others may stop
/// what works for the same user, but nothing with root or the screen.
pub const STOP: u64 = 10;
// 11 to 13 were for the storage before it had files.

/// Reads a part of a file. Takes the address of a `Transfer`, and returns how
/// much there was. That is only less than asked for at the end of the file.
pub const READ_FILE: u64 = 14;
/// Writes a part of a file, which gets made if it is not there. Takes the
/// address of a `Transfer`, where the offset can be `END`. All of it is safe
/// from a loss of power once this returns, and never only some of it.
pub const WRITE_FILE: u64 = 15;
/// Like `WRITE_FILE`, but the data takes the place of everything in the file.
/// The offset must be zero.
pub const REPLACE_FILE: u64 = 16;
/// Makes a folder. Takes the address and length of its path.
pub const MAKE_FOLDER: u64 = 17;
/// Deletes a file or an empty folder. Takes the address and length of its path.
pub const REMOVE: u64 = 18;
/// Moves or renames a file or folder. Takes the address and length of its path,
/// and then of the new one.
pub const MOVE: u64 = 19;
/// Describes a file or folder. Takes the address and length of its path, and
/// the address to put a `FileInfo` at.
pub const DESCRIBE: u64 = 20;
/// Lists a folder. Takes the address and length of its path, the address to put
/// a `FileInfo` at, and a place in the folder, which starts at zero. Returns the
/// next place, or zero if there was nothing left.
pub const LIST: u64 = 21;
/// Changes the folder where paths start that do not start with a slash. Takes
/// the address and length of its path. Programs start out with the folder of
/// whoever started them.
pub const SET_FOLDER: u64 = 22;
/// Returns the length of the path of the current folder. Takes the address and
/// size of a buffer to put it in.
pub const GET_FOLDER: u64 = 23;
/// Returns how much room there is for files, in bytes. Takes 0 for all of it, or
/// 1 for the free part, and the address and length of a path that is on the disk.
/// If the length is zero, this is about the disk of the current folder.
pub const SPACE: u64 = 24;
/// Plays sound after everything that this program has played before. Takes the
/// address of samples, and how many there are. Each has 16 bits for the left and
/// then the right speaker, and there are 48000 of them in a second. Returns when
/// all of them are on their way, which is a while before they can be heard.
pub const PLAY: u64 = 25;
/// Waits until the mouse does something. Takes the state that the program knows,
/// and the longest time to wait in milliseconds. Returns the new state, which
/// `Mouse` can decode. If buttons changed since the state that the program knows,
/// it gets one change after the other, so that no click is lost.
pub const READ_MOUSE: u64 = 26;
/// Returns the width of the screen in pixels, times 65536, plus its height.
pub const SCREEN_SIZE: u64 = 27;
/// Asks another device on the network for an answer. Takes its IPv4 address as a
/// number, and the longest time to wait in milliseconds. Returns how long it
/// took, in microseconds.
pub const PING: u64 = 28;
/// Finds the IPv4 address of a name. Takes the address and length of the name.
pub const LOOK_UP: u64 = 29;
/// Returns the IPv4 address of this device, as a number.
pub const OWN_ADDRESS: u64 = 30;
/// Changes how loud sound is. Takes a number up to 100, or `FOREVER` to leave it
/// as it is. Returns the volume.
pub const VOLUME: u64 = 31;
/// Gives back pages from `ALLOCATE`. Takes the address of the first one, and how
/// many. They do not have to be all pages of one call.
pub const RELEASE: u64 = 32;
/// Takes 0 to get the size of the device's memory, or 1 to get how much of that
/// is free. Both are in bytes.
pub const MEMORY: u64 = 33;

/// Asks another device for a connection. Takes its address, a port, and the
/// longest time to wait in milliseconds. Returns a number for the connection.
pub const CONNECT: u64 = 34;
/// Lets other devices ask for connections. Takes a port, and returns a number
/// for `ACCEPT`.
pub const LISTEN: u64 = 35;
/// Waits for another device to ask. Takes the number from `LISTEN`, and the
/// longest time to wait in milliseconds, or `FOREVER`. Returns a number for the
/// connection.
pub const ACCEPT: u64 = 36;
/// Sends data over a connection. Takes the number of the connection, and the
/// address and length of the data. Returns how much of it is on its way, which
/// can be less than all of it. The rest has to be sent with another call.
///
/// With 1 as the fourth argument, this never waits. Then it sends all of the data
/// or none of it, and only works with channels.
pub const SEND: u64 = 37;
/// Waits for data from a connection. Takes its number, the address and length of
/// a buffer, and the longest time to wait in milliseconds, or `FOREVER`. Returns
/// how much there was, where 0 means that the other end is done.
pub const RECEIVE: u64 = 38;
/// Ends a connection, stops listening, or closes a port for messages. Takes the
/// number. Whatever was sent before still arrives. This happens by itself when a
/// program ends.
pub const CLOSE: u64 = 39;
/// Returns the address at the other end of a connection, times 65536, plus the
/// port there. Takes the number of the connection.
pub const OTHER_END: u64 = 40;
/// Opens a port for messages, which are sent with the protocol UDP. Takes the
/// port, or 0 for any. Returns a number for it, times 65536, plus the port.
pub const OPEN_PORT: u64 = 41;
/// Sends a message, which may get lost. Takes the number from `OPEN_PORT`, an
/// address and port like those from `OTHER_END`, and the address and length of up
/// to `MAX_MESSAGE` bytes.
pub const SEND_MESSAGE: u64 = 42;
/// Waits for a message. Takes the same as `RECEIVE`. Returns the length of the
/// message times 2 to the power of 48, plus where it came from, like `OTHER_END`.
pub const RECEIVE_MESSAGE: u64 = 43;

/// Adds a thread, which shares everything with the rest of the program. Takes the
/// address of its first instruction, the end of its stack, an argument that ends
/// up in `rdi`, and what `SET_THREAD_POINTER` takes. Returns a number for it.
pub const START_THREAD: u64 = 44;
/// Ends the running thread. If it is the first one, that ends the program. Takes
/// the address of a 32-bit number, which becomes 1 once the thread does not use
/// its memory any more, as with `WAKE`. It can also be zero.
pub const END_THREAD: u64 = 45;
/// Waits until another thread uses `WAKE`. Takes the address of a 32-bit number,
/// what the thread thinks is there, and the longest time to wait in milliseconds,
/// or `FOREVER`. If there is another number by now, this returns at once. It works
/// between programs as well, if they share the memory.
pub const WAIT_ON: u64 = 46;
/// Wakes threads that wait for a number. Takes its address, and how many to wake
/// at most. Returns how many there were.
pub const WAKE: u64 = 47;
/// Chooses where the FS segment starts for the running thread. Takes an address.
pub const SET_THREAD_POINTER: u64 = 48;
/// Fills memory with random numbers that nobody can guess, which are good enough
/// for keys. Takes its address and length.
pub const RANDOM: u64 = 49;

/// Adds memory that other programs can use as well. Takes a number of pages, and
/// the address to put a secret number at. Returns the address of the memory. It is
/// there for as long as any program has it.
pub const SHARE: u64 = 50;
/// Adds memory that another program shares. Takes its secret number, and the
/// address to put the number of pages at. Returns the address of the memory.
pub const ATTACH: u64 = 51;
/// Takes out memory from `SHARE` or `ATTACH`. Takes its address.
pub const DETACH: u64 = 52;

/// Makes a channel, which is a connection between programs. It works like the ones
/// from `CONNECT`. Returns the number of one end. The other end has the next
/// number, and can go to another program with `START_IN`.
pub const MAKE_CHANNEL: u64 = 53;
/// Lets other programs find this one. Takes the address and length of a name, with
/// up to 64 letters. Returns a number for `ACCEPT`.
pub const OFFER: u64 = 54;
/// Makes a channel to the program that offers something with a name. Takes the
/// address and length of the name, and returns the number of the channel.
pub const JOIN: u64 = 55;
/// Starts a program that uses a channel instead of the screen and keyboard. So do
/// programs that it starts. Takes the address of a `StartInfo`, and returns the
/// same as `START`. A program with a window can show text of others like this.
pub const START_IN: u64 = 56;
/// Stops the program that uses the other end of a channel right now, as Control
/// and C does. Takes the number of the channel, and 1 if the program that the
/// channel was given to should stay. Then this fails with `NotFound` if it does
/// not wait for another one. It also does if the program has used `TAKE_STOP`. The
/// character 3 is for that one then.
pub const STOP_IN: u64 = 57;
/// Waits until at least one of several things happens. Takes the address of
/// `Source`s, how many there are, and the longest time to wait in milliseconds, or
/// `FOREVER`. Returns the place of the first one that is ready, starting at zero.
pub const WAIT_ANY: u64 = 58;

/// Draws on the screen, instead of the text there. Takes the address of a
/// `Picture`. Only the program that has the keyboard can do this, and text comes
/// back when it ends.
pub const DRAW: u64 = 59;
/// Waits until any key is pressed or released. Takes the longest time to wait in
/// milliseconds, or `FOREVER`. Returns what `KeyEvent` can decode. Afterwards,
/// Control and C is a key like any other. Control, Alt and Delete still stops the
/// program.
pub const READ_EVENT: u64 = 60;

/// Changes what the program can do with pages from `ALLOCATE`. Takes the address
/// of the first one, how many, and one of the numbers in `access`. No page can be
/// for writing and for running code at once.
pub const PROTECT: u64 = 61;

/// What `PROTECT` can do.
pub mod access {
    #![allow(dead_code, reason = "only programs need all of these")]

    /// Any use ends the program. This can catch a stack that gets too big.
    pub const NOTHING: u64 = 0;
    pub const READ: u64 = 1;
    /// What all pages start with.
    pub const WRITE: u64 = 2;
    pub const RUN: u64 = 3;
}

/// Turns the device off. Takes 0 for that, or 1 to start it again. Only returns if
/// it does not work.
pub const TURN_OFF: u64 = 62;
/// Describes something that is running. Takes a number, and the address of a
/// `TaskInfo` for the one with the next higher number. Fails with `NotFound` after
/// the last one.
pub const NEXT_TASK: u64 = 63;
/// Finds the programs that came with the system. Takes a place, which starts at
/// zero, and the address and size of a buffer for the name. Returns its length.
pub const PROGRAM_NAME: u64 = 64;
/// Describes Wi-Fi networks. Takes a place, and the address of a `WifiInfo`. Place
/// zero is the network that the device is in or joins, and the others are in
/// reach. Fails with `NotFound` after the last one.
pub const WIFI: u64 = 65;
/// Starts to join a Wi-Fi network. Takes the address and length of its name, then
/// of the password. An empty one means the one that was saved, or that there is
/// none. `WIFI` tells if it worked.
pub const JOIN_WIFI: u64 = 66;
/// Takes 0 to leave the Wi-Fi network, 1 to join it by itself from now on, or 2 to
/// forget the one with a name, and then its address and length.
pub const CHANGE_WIFI: u64 = 67;

/// Tells about the battery and the lid. Takes the address to put a `PowerInfo` at.
pub const POWER: u64 = 68;

/// The minutes between the clock of the device and `TIME`, which nobody but the
/// person knows. Takes 0 to return them, plus `MOST_CLOCK_SHIFT`, or 1 to change
/// them, and then the new ones, plus the same. They are kept over restarts.
pub const CLOCK_SHIFT: u64 = 69;
/// A bit more than a day, for clocks that are just wrong.
pub const MOST_CLOCK_SHIFT: i32 = 1560;
/// Writes the name of a keyboard layout to an address. Takes the number of the
/// layout, from zero on, the address, and how much space is there. Returns the
/// length, or `Error::NotFound` after the last one.
pub const LAYOUT_NAME: u64 = 72;
/// With 0, returns the number of the keyboard layout. With 1 and a number, changes
/// it, also after a restart. If only saving it fails, it still counts until then.
pub const LAYOUT: u64 = 73;
/// Lets the device rest: the screen gets black, and all programs stop until someone
/// presses a key or a button, or opens the lid. Returns after that. The kernel does
/// the same by itself when the lid closes.
pub const REST: u64 = 74;
/// Describes a place for a built-in disk. Takes its number, from zero to 7, and
/// the address of an `InstallPlace`. If there is no disk, this is an error.
pub const INSTALL_PLACE: u64 = 70;
/// Installs the kernel, and all programs that it started with, on a built-in disk.
/// It only uses space that belongs to no partition. Takes the `id` of the place,
/// and 1 if the firmware should start it without being asked. This takes a while.
pub const INSTALL: u64 = 71;

/// Tells whose a file or folder is, and what others may do with it. Takes the
/// address and length of its path. Returns the number of the user, plus one of the
/// `rights` times 65536.
pub const RIGHTS: u64 = 75;
/// Changes that. Takes the address and length of the path, the number of the new
/// owner, or `FOREVER` for the same one, and one of the `rights`. This is for the
/// owner, and only root can give it to someone else.
pub const SET_RIGHTS: u64 = 76;
/// Tells who a program works for. Takes its number, or zero for the one that asks.
/// Returns the number of the user, plus 65536 if the program has root, plus 2^32
/// times its `limits`.
pub const WHO: u64 = 77;
/// Describes an account. Takes a place, which starts at zero with root, and the
/// address of an `AccountInfo`. Fails with `NotFound` after the last one.
pub const ACCOUNT: u64 = 78;
/// Takes the number of a user, or `NOBODY`, and the address and length of the
/// password. The program works for that user from then on, in the user's folder,
/// and all other programs of the one before have to end. The same user again is a
/// way to check the password. This is only for the program that is the `GUARD`.
pub const SIGN_IN: u64 = 79;
/// Changes an account. Takes one of the numbers in `account`, the number of the
/// user, and the address and length of a text. Only root can do this.
pub const CHANGE_ACCOUNT: u64 = 80;
/// The name of the device. Takes 0, and the address and size of a buffer, to get it
/// and its length. With 1, and the address and length of a new one, changes it,
/// which only root can do.
pub const DEVICE_NAME: u64 = 81;
/// Lets the program ask the person, in the name of the kernel, whether others may
/// have root, and who is there. It has to have the screen, and to be one that came
/// with the system and that the kernel's prompt has started.
pub const GUARD: u64 = 82;
/// Gets what someone has to decide. Takes the address of a `Question`. Fails with
/// `NotFound` if there is nothing. This is only for the `GUARD`.
pub const QUESTION: u64 = 83;
/// Answers that. Takes the `id`, 1 for yes or 0 for no, and the address and length
/// of root's password. If that is wrong, the question stays. Only for the `GUARD`.
pub const ANSWER: u64 = 84;
/// Asks the person to give this program root until it ends, and waits for the
/// answer. Takes the address and length of a text that says what it is for. Fails
/// with `NotAllowed` after a no.
pub const SUDO: u64 = 85;
/// The same for another program that this one starts. Takes what `START` takes, and
/// returns the same. That one uses the terminal of this one.
pub const START_SUDO: u64 = 86;
/// Describes what a single program may not do. Takes a place, which starts at zero,
/// and the address of a `LimitInfo`. Fails with `NotFound` after the last one.
pub const LIMIT: u64 = 87;
/// Changes that. Takes the address and length of the name of a program, or of its
/// path, some of the `limits` together, and 1 to take that from it or 0 to give it
/// back. It counts when the program starts the next time. Only root can do this.
pub const SET_LIMIT: u64 = 88;
/// Returns how many threads the processors can run at the same time.
pub const PROCESSORS: u64 = 89;
/// Says with 1 that the program handles Control and C itself. It then gets the
/// character 3 for that, and nothing stops it. With 0, it is stopped again.
pub const TAKE_STOP: u64 = 90;

/// Opens a tunnel, which brings packets for certain addresses to this program
/// instead of a network card. `RECEIVE_MESSAGE` gets them, and `SEND_MESSAGE` to
/// port and address zero brings some back, all as IPv4 packets. Takes the address of
/// a `TunnelInfo`, and returns a number. Only root can do this, and only once.
pub const OPEN_TUNNEL: u64 = 91;
/// Keeps a program running in the background, for nobody but root, from now on and
/// from each start of the device. Takes what `START` takes. If the address of the
/// argument is zero, it stops the program and forgets it instead. Only root can do
/// this, and only with programs that came with the system.
pub const KEEP_RUNNING: u64 = 92;

/// What a tunnel is like. Addresses are numbers with the first byte highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "only programs make these")]
pub struct TunnelInfo {
    /// The address of this device in there.
    pub address: u32,
    /// How many of the first bits all addresses in there have in common.
    pub length: u32,
    /// Who knows the addresses of names in there.
    pub name_server: u32,
    pub names_length: u32,
    /// How these names end, after a dot. Those without a dot belong there as well.
    pub names: [u8; 64],
}

/// The biggest packet that fits through a tunnel.
pub const TUNNEL_PACKET: usize = 1280;

/// Not a user, but what a program works for while nobody has signed in.
pub const NOBODY: u64 = 0xFFFF;

/// What users other than the owner may do. Root may always do everything.
pub mod rights {
    /// They can read a file, or see what is in a folder.
    pub const READ: u8 = 0;
    /// Nothing at all. This also hides everything inside of a folder.
    pub const PRIVATE: u8 = 1;
    /// They can also change it. What gets made in such a folder is the same.
    pub const SHARED: u8 = 2;
}

/// What someone can take from a program, and from all that it starts. Calls for that
/// fail with `NotAllowed` then, unless it has root.
pub mod limits {
    /// Reaching other devices, and changing networks.
    pub const NETWORK: u32 = 1;
    /// Making sounds, and changing how loud they are.
    pub const SOUND: u32 = 2;
    /// Everything in `/users` and `/drives`.
    pub const FILES: u32 = 4;
    /// Asking for root.
    pub const SUDO: u32 = 8;
    pub const ALL: u32 = NETWORK | SOUND | FILES | SUDO;
}

/// What a program may not do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct LimitInfo {
    /// Some of the `limits` together.
    pub what: u32,
    pub program_length: u32,
    /// Its name if it came with the system, or else its path.
    pub program: [u8; MAX_PATH],
}

impl LimitInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        what: 0,
        program_length: 0,
        program: [0; MAX_PATH],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn program(&self) -> &str {
        let program = self.program.get(..self.program_length as usize);
        str::from_utf8(program.unwrap_or(&[])).unwrap_or("")
    }
}

/// What `CHANGE_ACCOUNT` can do.
pub mod account {
    /// Adds a user with this name. Takes no number, and returns the new one.
    pub const ADD: u64 = 0;
    /// Only root has to keep its name. The user's folder gets the new one as well.
    pub const RENAME: u64 = 1;
    /// The text is the new password. Without one, everybody can sign in.
    pub const SET_PASSWORD: u64 = 2;
    /// The user's folder stays, but belongs to root.
    pub const REMOVE: u64 = 3;
}

/// The longest name of a user or a device, and the longest password, in bytes.
pub const MAX_ACCOUNT_NAME: usize = 32;
pub const MAX_PASSWORD: usize = 128;

/// Someone who can use the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct AccountInfo {
    /// Zero is root.
    pub number: u32,
    /// 1 if it takes a password to sign in.
    pub has_password: u32,
    pub name_length: u32,
    pub name_bytes: [u8; MAX_ACCOUNT_NAME],
}

impl AccountInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        number: 0,
        has_password: 0,
        name_length: 0,
        name_bytes: [0; MAX_ACCOUNT_NAME],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn name(&self) -> &str {
        let name = self.name_bytes.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// A program wants root, and someone has to decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Question {
    pub id: u64,
    /// The program that asks.
    pub task: u64,
    /// 1 if it wants to start the program that this describes, or zero if it is
    /// that one itself.
    pub is_start: u32,
    /// 1 if a yes takes root's password.
    pub needs_password: u32,
    /// Where the program is, or only its name if it came with the system.
    pub program_length: u32,
    /// Its argument if `is_start`, or else what it says that it wants to do. Only
    /// the start, if it is long.
    pub text_length: u32,
    pub program: [u8; MAX_PATH],
    pub text: [u8; 256],
}

impl Question {
    pub const EMPTY: Self = Self {
        id: 0,
        task: 0,
        is_start: 0,
        needs_password: 0,
        program_length: 0,
        text_length: 0,
        program: [0; MAX_PATH],
        text: [0; 256],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn program(&self) -> &str {
        let program = self.program.get(..self.program_length as usize);
        str::from_utf8(program.unwrap_or(&[])).unwrap_or("")
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn text(&self) -> &str {
        let text = self.text.get(..self.text_length as usize);
        str::from_utf8(text.unwrap_or(&[])).unwrap_or("")
    }
}

/// The most that fits into a message.
pub const MAX_MESSAGE: usize = 1472;

/// The offset where a file ends.
pub const END: u64 = u64::MAX;
/// The longest path, in bytes.
pub const MAX_PATH: usize = 256;
/// The longest name of a file or folder, in bytes.
pub const MAX_NAME: usize = 96;

/// What to read or write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Transfer {
    /// The address and length of the file's path.
    pub path: [u64; 2],
    /// Where to start in the file.
    pub offset: u64,
    /// The address and length of the data in memory.
    pub data: [u64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct FileInfo {
    /// In bytes.
    pub size: u64,
    /// When it was last changed, in seconds since the start of 1970. It is zero
    /// if the device had no clock.
    pub changed: u64,
    /// 1 for a folder, and 0 for a file.
    pub folder: u32,
    pub name_length: u32,
    pub name_bytes: [u8; MAX_NAME],
}

impl FileInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        size: 0,
        changed: 0,
        folder: 0,
        name_length: 0,
        name_bytes: [0; MAX_NAME],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn is_folder(&self) -> bool {
        self.folder != 0
    }

    /// Only the top folder has no name.
    #[allow(dead_code, reason = "only programs need this")]
    pub fn name(&self) -> &str {
        let name = self.name_bytes.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// A program to start, and what it uses instead of the screen and the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct StartInfo {
    /// The address and length of its name.
    pub name: [u64; 2],
    /// The address and length of its argument.
    pub argument: [u64; 2],
    /// One end of a channel, which belongs to the new program from then on.
    /// It sends the text there, and gets the characters that were typed.
    pub terminal: u64,
}

/// Something to wait for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Source {
    /// One of the numbers below.
    pub kind: u64,
    /// What it means depends on that.
    pub value: u64,
}

impl Source {
    /// Never ready.
    pub const NOTHING: u64 = 0;
    /// Something was typed.
    pub const KEYS: u64 = 1;
    /// The mouse is not in the state any more that the value describes.
    pub const MOUSE: u64 = 2;
    /// There is something to receive or to accept, or the other end is done. The
    /// value is a number from `CONNECT`, `LISTEN`, `OPEN_PORT`, `JOIN` and so on.
    pub const CONNECTION: u64 = 3;
    /// A program has ended. The value is its number.
    pub const PROGRAM: u64 = 4;
    /// Another question is there than the one with this `id`. Only for the `GUARD`.
    pub const QUESTION: u64 = 5;
}

/// Pixels to draw. Each has 32 bits, with blue in the lowest 8, then green and red.
/// The highest ones do not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Picture {
    /// The address of the first one, which is at the top left.
    pub pixels: u64,
    /// How many there are from one row to the next.
    pub stride: u32,
    pub width: u32,
    pub height: u32,
    /// Where on the screen it goes, from the top left.
    pub x: u32,
    pub y: u32,
    pub reserved: u32,
}

/// A key that someone has pressed or released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// Which key it is. These are the codes of PS/2 keyboards (set 1), and say
    /// where a key is, not what is printed on it. Keys with the prefix E0 have
    /// `EXTENDED` added to them.
    pub code: u16,
    /// Holding a key down presses it again and again.
    pub is_pressed: bool,
    /// The keys that are held down now, from the numbers below.
    pub held: u8,
    /// What it types, or zero. Control and Alt do not change it, but on many
    /// layouts the right Alt key is no Alt, and does. An accent that waits for a
    /// letter comes together with that one. If they do not fit, the accent comes
    /// first, with the code zero.
    pub character: char,
}

impl KeyEvent {
    pub const NOTHING: Self = Self {
        code: 0,
        is_pressed: false,
        held: 0,
        character: '\0',
    };

    pub const EXTENDED: u16 = 0x100;
    /// The button that turns the device on. It only gets pressed, never released.
    pub const POWER: u16 = Self::EXTENDED | 0x5E;

    pub const SHIFT: u8 = 1 << 0;
    pub const CONTROL: u8 = 1 << 1;
    pub const ALT: u8 = 1 << 2;
    pub const WINDOWS: u8 = 1 << 3;
    pub const CAPS_LOCK: u8 = 1 << 4;

    pub fn to_code(self) -> u64 {
        u64::from(self.code)
            | u64::from(self.is_pressed) << 16
            | u64::from(self.held) << 24
            | u64::from(self.character) << 32
    }

    /// The small letter for shortcuts, which are the same with Shift and Caps Lock.
    #[allow(dead_code, reason = "only programs need this")]
    pub fn letter(self) -> char {
        self.character.to_ascii_lowercase()
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: u64) -> Self {
        Self {
            code: code as u16,
            is_pressed: code >> 16 & 1 != 0,
            held: (code >> 24) as u8,
            character: char::from_u32((code >> 32) as u32).unwrap_or('\0'),
        }
    }
}

/// Something that is running.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct TaskInfo {
    pub id: u64,
    /// How long it has used a processor so far, in microseconds. More than one of them
    /// at the same time counts more than once.
    pub used: u64,
    /// Its own memory in bytes. For parts of the kernel, this is zero.
    pub memory: u64,
    /// How many there are, counting the first one.
    pub threads: u32,
    /// 1 for programs, and 0 for parts of the kernel.
    pub is_program: u32,
    /// 1 if it uses a processor right now.
    pub is_running: u32,
    /// Who it works for, and 1 if it has root all the same.
    pub user: u32,
    pub has_root: u32,
    pub name_length: u32,
    pub name: [u8; 64],
}

/// A Wi-Fi network.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WifiInfo {
    /// Only for the one that the device is in: one of the first three numbers.
    pub state: u32,
    /// Why it did not work the last time, or zero.
    pub problem: u32,
    /// One of the numbers for that.
    pub security: u32,
    pub channel: u32,
    /// In dBm, so less than zero, and more is better.
    pub signal: i32,
    pub name_length: u32,
    pub name: [u8; 32],
}

impl WifiInfo {
    pub const NOT_CONNECTED: u32 = 0;
    pub const JOINING: u32 = 1;
    pub const CONNECTED: u32 = 2;

    pub const NOT_FOUND: u32 = 1;
    pub const REFUSED: u32 = 2;
    pub const NO_ANSWER: u32 = 3;
    pub const WRONG_PASSWORD: u32 = 4;
    pub const OTHER_SECURITY: u32 = 5;

    pub const OPEN: u32 = 0;
    pub const PASSWORD: u32 = 1;
    pub const UNSUPPORTED: u32 = 2;

    pub const EMPTY: Self = Self {
        state: 0,
        problem: 0,
        security: 0,
        channel: 0,
        signal: 0,
        name_length: 0,
        name: [0; 32],
    };
}

/// What the mouse is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mouse {
    /// Where the pointer is, in pixels from the top left of the screen.
    pub x: u16,
    pub y: u16,
    /// A bit for each button that is held down: left, right, middle, and others.
    pub buttons: u8,
    /// Goes up when the wheel turns away from the person, and down when it turns
    /// back. It starts over at both ends, so only the difference matters.
    pub wheel: u8,
    /// Counts how often a button was pressed, and starts over as well.
    pub presses: u8,
}

impl Mouse {
    pub fn to_code(self) -> u64 {
        u64::from(self.x)
            | u64::from(self.y) << 16
            | u64::from(self.buttons) << 32
            | u64::from(self.wheel) << 40
            | u64::from(self.presses) << 48
    }

    pub fn from_code(code: u64) -> Self {
        Self {
            x: code as u16,
            y: (code >> 16) as u16,
            buttons: (code >> 32) as u8,
            wheel: (code >> 40) as u8,
            presses: (code >> 48) as u8,
        }
    }
}

pub const FOREVER: u64 = u64::MAX;
pub const PAGE_SIZE: usize = 4096;
/// Reading and writing files is fastest in pieces of this size.
pub const BLOCK_SIZE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum Error {
    /// There is no system call with this number.
    UnknownCall = -1,
    /// The program may not use this memory.
    BadAddress = -2,
    BadArgument = -3,
    NotFound = -4,
    TimedOut = -5,
    OutOfMemory = -6,
    /// No disk has a partition for unoKernel.
    NoStorage = -7,
    DeviceFailed = -8,
    TooManyTasks = -9,
    /// The file is not a program that the kernel can run.
    BadProgram = -10,
    /// Someone wants this program to stop.
    Stopping = -11,
    /// There is no device for this.
    NoDevice = -12,
    /// The device is not connected to a network that leads there.
    NoNetwork = -13,
    AlreadyExists = -14,
    /// Something in a path is a file, but has to be a folder.
    NotAFolder = -15,
    IsAFolder = -16,
    /// Only empty folders can be deleted.
    NotEmpty = -17,
    /// There is no room for this on the disk.
    Full = -18,
    /// The path is too long or too deep, has a name that is not allowed, or
    /// cannot be used for this.
    BadName = -19,
    /// The disk has lost something that is needed for this.
    Damaged = -20,
    /// The partition has something else on it than files from unoKernel.
    NotFormatted = -21,
    /// The other device does not want this connection.
    Refused = -22,
    /// The connection does not exist any more.
    Disconnected = -23,
    /// Another program has this port.
    AlreadyInUse = -24,
    /// This can only be read.
    ReadOnly = -25,
    /// This is up to root, or to whoever owns it.
    NotAllowed = -26,
    WrongPassword = -27,
    /// After some wrong passwords, the next one has to wait.
    TooManyTries = -28,
}

impl Error {
    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: i64) -> Self {
        match code {
            -2 => Self::BadAddress,
            -3 => Self::BadArgument,
            -4 => Self::NotFound,
            -5 => Self::TimedOut,
            -6 => Self::OutOfMemory,
            -7 => Self::NoStorage,
            -8 => Self::DeviceFailed,
            -9 => Self::TooManyTasks,
            -10 => Self::BadProgram,
            -11 => Self::Stopping,
            -12 => Self::NoDevice,
            -13 => Self::NoNetwork,
            -14 => Self::AlreadyExists,
            -15 => Self::NotAFolder,
            -16 => Self::IsAFolder,
            -17 => Self::NotEmpty,
            -18 => Self::Full,
            -19 => Self::BadName,
            -20 => Self::Damaged,
            -21 => Self::NotFormatted,
            -22 => Self::Refused,
            -23 => Self::Disconnected,
            -24 => Self::AlreadyInUse,
            -25 => Self::ReadOnly,
            -26 => Self::NotAllowed,
            -27 => Self::WrongPassword,
            -28 => Self::TooManyTries,
            _ => Self::UnknownCall,
        }
    }
}

impl Error {
    pub fn message(&self) -> &'static str {
        match self {
            Self::UnknownCall => "the kernel cannot do this",
            Self::BadAddress => "the memory does not belong to the program",
            Self::BadArgument => "this makes no sense",
            Self::NotFound => "it does not exist",
            Self::TimedOut => "there was no answer in time",
            Self::OutOfMemory => "there is not enough memory",
            Self::NoStorage => "no disk has a partition for unoKernel",
            Self::DeviceFailed => "the device reports a problem",
            Self::TooManyTasks => "too many are running",
            Self::BadProgram => "it is not a program for this kernel",
            Self::Stopping => "it was stopped",
            Self::NoDevice => "there is no device for this",
            Self::NoNetwork => "there is no network that leads there",
            Self::AlreadyExists => "it exists already",
            Self::NotAFolder => "it is not a folder",
            Self::IsAFolder => "it is a folder",
            Self::NotEmpty => "the folder is not empty",
            Self::Full => "the disk is full",
            Self::BadName => "the path cannot be used for this",
            Self::Damaged => "the disk is damaged there",
            Self::NotFormatted => "the partition has something else on it",
            Self::Refused => "the other device refuses",
            Self::Disconnected => "the connection is broken",
            Self::AlreadyInUse => "something else uses this already",
            Self::ReadOnly => "this can only be read",
            Self::NotAllowed => "this is not allowed without root",
            Self::WrongPassword => "the password is wrong",
            Self::TooManyTries => "too many wrong passwords, wait a moment",
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

/// A built-in disk, and what installing the kernel there would do.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallPlace {
    pub id: u64,
    /// All sizes are in bytes.
    pub size: u64,
    /// How much it would take from the space that belongs to no partition.
    pub room: u64,
    /// One of the numbers below.
    pub state: u32,
    pub model_length: u32,
    pub model: [u8; 64],
}

impl InstallPlace {
    pub const READY: u32 = 0;
    /// The kernel is there already, and gets replaced. All files stay.
    pub const UPDATE: u32 = 1;
    /// The partitions of others take all the space.
    pub const NO_ROOM: u32 = 2;
    /// The disk has something on it, but not the table that this needs.
    pub const OTHER_TABLE: u32 = 3;
    pub const DAMAGED: u32 = 4;

    pub const EMPTY: Self = Self {
        id: 0,
        size: 0,
        room: 0,
        state: Self::READY,
        model_length: 0,
        model: [0; 64],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn model(&self) -> &str {
        let model = self.model.get(..self.model_length as usize);
        str::from_utf8(model.unwrap_or(&[])).unwrap_or("")
    }
}

/// The battery, the charger and the lid. Desktops have none of them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerInfo {
    /// These bits: `HAS_BATTERY` and the ones after it.
    pub state: u32,
    /// How full the batteries are, from 0 to 100.
    pub percent: u32,
    /// How long they last, or how long it takes to charge them. Zero if that is
    /// not known.
    pub minutes: u32,
    pub reserved: u32,
}

impl PowerInfo {
    pub const HAS_BATTERY: u32 = 1 << 0;
    pub const CHARGING: u32 = 1 << 1;
    /// The device runs on its battery.
    pub const DISCHARGING: u32 = 1 << 2;
    pub const HAS_LID: u32 = 1 << 3;
    pub const LID_CLOSED: u32 = 1 << 4;
}

/// How a program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Exited(u32),
    /// It did something that is not allowed.
    Crashed,
    /// Someone stopped it.
    Stopped,
}

impl Ending {
    #[allow(dead_code, reason = "only the kernel needs this")]
    pub fn to_code(self) -> u64 {
        match self {
            Self::Exited(code) => code.into(),
            Self::Crashed => 1 << 32,
            Self::Stopped => 2 << 32,
        }
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: u64) -> Self {
        match code >> 32 {
            0 => Self::Exited(code as u32),
            1 => Self::Crashed,
            _ => Self::Stopped,
        }
    }
}
