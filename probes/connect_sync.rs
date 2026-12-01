fn main() {
    if std::env::args().any(|arg| arg == "--sync") {
        let _ = std::net::TcpStream::connect("10.0.0.5:8080");
    }
}
