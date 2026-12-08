//! Two cores over real UDP sockets on 127.0.0.1 through the AXUDP device adapter: connect,
//! text both ways, disconnect.

#[test]
fn axudp_qso() {
    paxon::selftest::axudp(|s| println!("{s}")).unwrap();
}
