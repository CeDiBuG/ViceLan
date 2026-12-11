//! The LAN relay as a program of its own, for a PC that is not running the
//! game (or that wants the relay up before it starts):
//!
//! ```text
//! lanrelay                 # listens on 0.0.0.0:7777
//! lanrelay --port 9000
//! ```
//!
//! The same server runs inside the game: Addons > Kerosene Multi > Local
//! network > Host a LAN server.  See [`kerosene_multi::relay`].

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use kerosene_multi::relay;

fn main() {
    let mut port = 7777u16;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "-h" | "--help" => {
                println!("usage: lanrelay [--port N]   (default 7777)");
                return;
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    match relay::local_ip() {
        Some(ip) => {
            println!("lanrelay: on every PC, in the game: Addons > Kerosene Multi > Multiplayer,");
            println!("          \"Join a LAN server\" = {ip}:{port}");
            println!("          (or lan_host={ip}:{port} in Multi/settings.ini)");
        }
        None => println!("lanrelay: find this PC's IP with `ipconfig`; the address to join is <IP>:{port}"),
    }
    let log: relay::Log = Arc::new(|line: &str| println!("{line}"));
    if let Err(why) = relay::serve(port, Arc::new(AtomicBool::new(false)), log) {
        eprintln!("lanrelay: {why}");
        std::process::exit(1);
    }
}
