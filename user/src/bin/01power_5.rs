#![no_std]
#![no_main]

use user_lib::println;

#[unsafe(no_mangle)]
fn main() -> i32 {
    let mut result = 1u64;
    let iterations = 200_000;
    for i in 1..=iterations {
        result = result * 5 % 998_244_353;
        if i % 10_000 == 0 {
            println!("power_5 [{}/{}]", i, iterations);
        }
    }
    println!("5^{} = {}", iterations, result);
    println!("Test power_5 OK!");
    0
}
