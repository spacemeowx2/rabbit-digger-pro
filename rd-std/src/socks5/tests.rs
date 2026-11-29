use super::*;
use crate::builtin::local::LocalNet;
use crate::tests::{
    assert_echo, assert_echo_udp, get_registry, spawn_echo_server, spawn_echo_server_udp, TestNet,
};
use rd_interface::IntoAddress;
use rd_interface::{Context, IServer, IntoDyn};
use std::time::Duration;
use tokio::time::{sleep, timeout};

#[test]
fn test_socks5_smoke() {
    let mut registry = get_registry();
    super::init(&mut registry).unwrap();
}

#[tokio::test]
async fn test_socks5_server_client() {
    let local = TestNet::new().into_dyn();
    spawn_echo_server(&local, "127.0.0.1:26666").await;
    spawn_echo_server_udp(&local, "127.0.0.1:26666").await;

    let server = server::Socks5::new(
        local.clone(),
        local.clone(),
        "127.0.0.1:16666".into_address().unwrap(),
    );
    tokio::spawn(async move {
        server
            .start(&rd_interface::EngineContext {
                side_effects: std::sync::Arc::new(tokio::sync::Mutex::new(
                    rd_interface::SideEffectManager::in_memory(),
                )),
            })
            .await
    });

    sleep(Duration::from_secs(1)).await;

    let client =
        client::Socks5Client::new(local, "127.0.0.1:16666".into_address().unwrap()).into_dyn();

    assert_echo(&client, "127.0.0.1:26666").await;
    assert_echo_udp(&client, "127.0.0.1:26666").await;
}

#[tokio::test]
async fn test_udp_association_closes_on_control_eof_while_idle() {
    let net = LocalNet::default().into_dyn();
    let listener = net
        .tcp_bind(&mut Context::new(), &"127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let proxy_addr = listener.local_addr().await.unwrap();
    let server = Socks5Server::new(net.clone(), net.clone());
    let serve = tokio::spawn(async move {
        let (socket, addr) = listener.accept().await.unwrap();
        server.serve_connection(socket, addr).await
    });

    let client = Socks5Client::new(net, proxy_addr.into()).into_dyn();
    timeout(Duration::from_secs(5), async {
        let udp = client
            .udp_bind(&mut Context::new(), &"0.0.0.0:0".parse().unwrap())
            .await
            .unwrap();
        drop(udp);
        serve.await.unwrap().unwrap();
    })
    .await
    .expect("idle UDP association did not end after control EOF");
}
