//! Accept local HTTP and LAN HTTPS on one port. A plain LAN connection
//! can only probe the public identity or navigate to the HTTPS entry point.
use super::save;
use crate::{Result, storage};
use axum::{
    extract::connect_info::Connected,
    serve::{IncomingStream, Listener},
};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use serde::{Deserialize, Serialize};
use std::{
    io,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{ServerConfig, crypto::aws_lc_rs, pki_types::PrivatePkcs8KeyDer},
};

#[derive(Serialize, Deserialize)]
struct Root {
    pem: String,
    key: String,
}

pub(crate) struct Authority {
    pub(crate) pem: String,
    issuer: Issuer<'static, KeyPair>,
    leaf: Mutex<Option<(Vec<String>, time::OffsetDateTime, TlsAcceptor)>>,
}

impl Authority {
    pub(super) fn open(home: &Path) -> Result<Self> {
        let path = home.join("lan-identity.json");
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params
            .distinguished_name
            .push(DnType::CommonName, "Ossia local library");
        params.key_usages.push(KeyUsagePurpose::KeyCertSign);
        let root: Root = if path.try_exists().map_err(storage)? {
            serde_json::from_reader(std::fs::File::open(path).map_err(storage)?).map_err(storage)?
        } else {
            let key = KeyPair::generate().map_err(storage)?;
            let root = Root {
                pem: params.self_signed(&key).map_err(storage)?.pem(),
                key: key.serialize_pem(),
            };
            save(&path, &root)?;
            root
        };
        let issuer = Issuer::new(params, KeyPair::from_pem(&root.key).map_err(storage)?);
        Ok(Self {
            pem: root.pem,
            issuer,
            leaf: Mutex::new(None),
        })
    }

    fn acceptor(&self, hosts: &[String]) -> Result<TlsAcceptor> {
        let mut cache = self.leaf.lock().unwrap();
        let now = time::OffsetDateTime::now_utc();
        if let Some((addresses, until, acceptor)) = &*cache
            && addresses == hosts
            && now < *until
        {
            return Ok(acceptor.clone());
        }
        let mut params = CertificateParams::new(hosts.to_vec()).map_err(storage)?;
        params.distinguished_name.push(DnType::CommonName, "Ossia");
        params
            .extended_key_usages
            .push(ExtendedKeyUsagePurpose::ServerAuth);
        params.key_usages.push(KeyUsagePurpose::DigitalSignature);
        params.not_before = now - time::Duration::days(1);
        params.not_after = now + time::Duration::days(90);
        let key = KeyPair::generate().map_err(storage)?;
        let leaf = params.signed_by(&key, &self.issuer).map_err(storage)?;
        let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(storage)?
            .with_no_client_auth()
            .with_single_cert(
                vec![leaf.der().clone()],
                PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            )
            .map_err(storage)?;
        let acceptor = TlsAcceptor::from(Arc::new(config));
        *cache = Some((
            hosts.to_vec(),
            now + time::Duration::days(80),
            acceptor.clone(),
        ));
        Ok(acceptor)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Peer {
    pub(crate) address: SocketAddr,
    pub(crate) tls: bool,
}

impl Connected<IncomingStream<'_, WebListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, WebListener>) -> Self {
        *stream.remote_addr()
    }
}

pub(crate) trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}
type Connection = (Box<dyn Stream>, Peer);

pub(crate) struct WebListener {
    inner: TcpListener,
    runtime: Arc<crate::Runtime>,
    pending: JoinSet<Option<Connection>>,
}

impl WebListener {
    pub(crate) fn new(inner: TcpListener, runtime: Arc<crate::Runtime>) -> Self {
        Self {
            inner,
            runtime,
            pending: JoinSet::new(),
        }
    }
}

async fn negotiate(
    socket: TcpStream,
    address: SocketAddr,
    runtime: Arc<crate::Runtime>,
) -> Option<Connection> {
    let mut byte = [0];
    socket.peek(&mut byte).await.ok()?;
    let tls = byte[0] == 22;
    let stream: Box<dyn Stream> = if tls {
        let acceptor = runtime
            .lan
            .get()?
            .authority
            .acceptor(&runtime.web_access().allowed_hosts)
            .ok()?;
        Box::new(acceptor.accept(socket).await.ok()?)
    } else {
        Box::new(socket)
    };
    Some((stream, Peer { address, tls }))
}

impl Listener for WebListener {
    type Io = Box<dyn Stream>;
    type Addr = Peer;

    fn local_addr(&self) -> io::Result<Peer> {
        Ok(Peer {
            address: self.inner.local_addr()?,
            tls: false,
        })
    }

    async fn accept(&mut self) -> Connection {
        loop {
            tokio::select! {
                result = self.pending.join_next(), if !self.pending.is_empty() => {
                    if let Some(Ok(Some(connection))) = result {
                        return connection;
                    }
                },
                (socket, address) = Listener::accept(&mut self.inner), if self.pending.len() < 64 => {
                    if self.runtime.lan.get().is_none() {
                        return (Box::new(socket), Peer { address, tls: false });
                    }
                    let runtime = self.runtime.clone();
                    self.pending.spawn(async move {
                        tokio::time::timeout(Duration::from_secs(5), negotiate(socket, address, runtime))
                            .await.ok().flatten()
                    });
                }
            }
        }
    }
}
