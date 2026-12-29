use sim3x_xplane::requests;

use super::*;

/// A host that was held up finds all that was sent meanwhile, on any computer. A system may
/// deliver a datagram some time after it has been sent, and does so in a few of a hundred.
#[test]
fn what_it_has_sent_is_there() {
    let mut xplane = StandIn::start();
    let host = UdpSocket::bind("127.0.0.1:0").unwrap();
    host.send_to(&requests()[0], xplane.address()).unwrap();
    xplane.take();
    host.set_nonblocking(true).unwrap();
    let mut buffer = [0; 1_024];
    for sent in 0..5_000 {
        xplane.send();
        let received = host.recv(&mut buffer);
        assert!(received.is_ok(), "number {sent}: {received:?}");
    }
}
