#![no_std]
#![no_main]

use user_lib::{get_time, println, yield_};

#[unsafe(no_mangle)]
fn main() -> i32 {
    let start = get_time();
    while get_time() - start < 3000 {
        yield_();
    }
    println!("Test sleep OK! elapsed = {} ms", get_time() - start);
    0
}
