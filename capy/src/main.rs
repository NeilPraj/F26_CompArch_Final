use crate::isa::decode;

mod isa; 
fn main() {
    println!("Hello, world!");
    let test : u16 = 0xF000; 
    decode(test); 
}
