#![no_std]
#![no_main]

use user_lib::println;

#[unsafe(no_mangle)]
fn main() -> i32 {
    let mut result = 1u64;
    for n in 1..=10 {
        result *= n;
    }
    println!("[factorial] 10! = {}", result);
    0
}
