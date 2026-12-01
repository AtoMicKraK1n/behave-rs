fn main() {
    let data = std::fs::read("in.txt").expect("read in.txt");
    std::fs::write("out.txt", data).expect("write out.txt");
}
