pub enum Transport {
    Ipc,
    Udp {
        request_endpoint:  String, // where requests flow  (client pub → server sub)
        response_endpoint: String, // where responses flow (server pub → client sub)
    },
}

impl Transport {
    pub fn ipc() -> Self {
        Self::Ipc
    }

    pub fn udp(
        request_endpoint:  impl Into<String>,
        response_endpoint: impl Into<String>,
    ) -> Self {
        Self::Udp {
            request_endpoint:  request_endpoint.into(),
            response_endpoint: response_endpoint.into(),
        }
    }

    pub(crate) fn request_channel(&self) -> String {
        match self {
            Self::Ipc => "aeron:ipc".to_string(),
            Self::Udp { request_endpoint, .. } => {
                format!("aeron:udp?endpoint={request_endpoint}")
            }
        }
    }

    pub(crate) fn response_channel(&self) -> String {
        match self {
            Self::Ipc => "aeron:ipc".to_string(),
            Self::Udp { response_endpoint, .. } => {
                format!("aeron:udp?endpoint={response_endpoint}")
            }
        }
    }
}
