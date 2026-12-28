//! The numbers of all system calls, and what each one takes and returns.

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

/// Plays sound after everything that this thread has played before. What other
/// threads play can be heard at the same time. Takes the
/// address of samples, and how many there are. Each has 16 bits for the left and
/// then the right speaker, and there are 48000 of them in a second. Waits until
/// all of them are on their way, which is a while before they can be heard. Returns
/// how many samples of this thread are not played yet, also if there are no new ones.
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

/// Writes the name of a keyboard layout to an address. Takes the number of the
/// layout, from zero on, the address, how much space is there, and 1 for its short
/// name instead, such as "de". Returns the length, or `Error::NotFound` after the
/// last one.
pub const LAYOUT_NAME: u64 = 72;

/// What the keys type. Someone can choose two layouts, and go to the other one with
/// Windows and Space. If neither has Latin letters, the layout with number 0 takes
/// part as well. Takes one of these:
/// - 0 returns the number of the layout that counts now.
/// - 1 and a number changes the first one, and uses it.
/// - 2 returns the first one, and the second one plus 1 in the upper 32 bits, or
///   zero there if nobody has chosen one. Bit 62 says if there is more than one to
///   switch between.
/// - 3 and the same changes both. The one that counts now stays if it is in there.
/// - 4 and a number plus 1 goes to one that takes part, or with zero to the next.
///
/// The choice stays after a restart. If only saving it fails, it counts until then.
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

/// The file `fonts/letters.bin` of the disk that the kernel started from, which has the
/// letters of many languages. Takes 0 to get its size, and 1 to get the address where
/// the program can read it from then on. Fails with `NotFound` if it is not there.
pub const LETTERS: u64 = 93;

/// Describes one battery. Takes a place, which starts at zero, and the address of a
/// `BatteryInfo`. Fails with `NotFound` after the last one.
pub const BATTERY: u64 = 94;

/// Tells how full the batteries were in the last day, or since the device started.
/// Takes the address for some `PowerSample`s, and how many fit there. The oldest one
/// comes first. Returns how many there are.
pub const POWER_HISTORY: u64 = 95;

/// When the device saves power. Takes 0 to return the code of a `PowerSaver`, or 1 and
/// a new one, which is kept over restarts.
pub const POWER_SAVER: u64 = 96;
