#![no_std]
#![no_main]

use user_lib::{print, println, yield_};

#[unsafe(no_mangle)]
fn main() -> i32 {
    for round in 1..=5 {
        for _ in 0..10 {
            print!("A");
        }
        println!(" [{}/5]", round);
        yield_();
    }

    println!("Test write_a OK!");
    0
}
