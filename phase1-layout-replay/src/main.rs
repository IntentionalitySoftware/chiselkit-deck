use std::io::{stdin, stdout, Read, Write};

fn main() {
    let mut request = Vec::new();
    stdin().read_to_end(&mut request).unwrap();
    stdout().write_all(&deck_fit::run(&request)).unwrap();
}
