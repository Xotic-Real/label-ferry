//! The label tool for a web page, as a WebAssembly module without any imports: it can compute, and nothing else.
//! rustc builds this file, since the Rattle compiler has no WebAssembly output. Everything that it calls is the
//! same source that the command-line program is made of.
//!
//! A page asks for room, puts bytes there and calls a function with them. The answer stays where `answer_at`
//! says, `answer_size` long, until the next call.

mod address;
mod csv;
mod json;
mod merge;
mod read;
mod record;
mod secrets;
mod session;
mod sha256;
mod table;
mod text;
mod wallets;
mod write;

use std::cell::RefCell;

struct State {
    session: session::Session,
    given: Vec<u8>,
    answer: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<T>(act: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        act(state.get_or_insert_with(|| State { session: session::Session::new(), given: Vec::new(), answer: Vec::new() }))
    })
}

/// Makes room for the bytes of the next call, and says where it is.
#[unsafe(no_mangle)]
pub extern "C" fn room(size: usize) -> *mut u8 {
    with(|state| {
        state.given = vec![0; size];
        state.given.as_mut_ptr()
    })
}

/// Opens a file. The room has its name, which is `name` bytes long, and then its contents.
#[unsafe(no_mangle)]
pub extern "C" fn open(name: usize) {
    with(|state| {
        let mut given = std::mem::take(&mut state.given);
        let bytes = given.split_off(name.min(given.len()));
        let name = String::from_utf8_lossy(&given).into_owned();
        state.session.open(&name, bytes, read::NO_CHOICE);
        state.answer = state.session.answer("{\"do\":\"overview\"}").into_bytes();
    });
}

/// Does what the room asks for, in JSON.
#[unsafe(no_mangle)]
pub extern "C" fn ask() {
    with(|state| {
        let given = std::mem::take(&mut state.given);
        state.answer = state.session.answer(&String::from_utf8_lossy(&given)).into_bytes();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn answer_at() -> *const u8 {
    with(|state| state.answer.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn answer_size() -> usize {
    with(|state| state.answer.len())
}
