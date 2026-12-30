extern crate cmdline;

fn main() {
    for input in std::env::args().skip(1) {
        let mut cursor = cmdline::NextArg::new(input.as_bytes());
        while let Some(arg) = cursor.next_arg() {
            if cursor.value(&arg).is_none() && cursor.param(&arg) == b"--" {
                break;
            }
            let param = String::from_utf8_lossy(cursor.param(&arg));
            let value = cursor
                .value(&arg)
                .map(|value| String::from_utf8_lossy(value).into_owned())
                .unwrap_or_else(|| "<NULL>".into());
            println!("{}|{}", param, value);
        }
    }
}
