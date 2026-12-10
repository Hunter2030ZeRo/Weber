use std::cell::Cell;

use servo::{BrowsingContextId, PipelineId, WebView, WeberBridgeSource};
use url::Url;

/// Each native window admits the top-level document of its launch origin.
pub(crate) struct Bridge {
    origin: Option<Url>,
    committed: Cell<Option<PipelineId>>,
    document: Cell<Option<Document>>,
    generation: Cell<u64>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct Document {
    pub(crate) pipeline: PipelineId,
    generation: u64,
}

impl Bridge {
    pub(crate) fn new(url: &Url) -> Self {
        let local = url.scheme() == "weber-app"
            && url.host_str().is_some_and(|host| {
                crate::assets::application()
                    .map_or(host == "desktop", |app| app.origin_host() == host)
            });
        let development = matches!(url.scheme(), "http" | "https")
            && url.host_str() == Some("127.0.0.1")
            && std::env::var_os("WEBER_NATIVE_CAPABILITY").is_some();
        Self {
            origin: (local || development).then(|| url.clone()),
            committed: Cell::new(None),
            document: Cell::new(None),
            generation: Cell::new(0),
        }
    }

    pub(crate) fn trusts_url(&self, url: &Url) -> bool {
        self.origin.as_ref().is_some_and(|origin| {
            origin.scheme() == url.scheme()
                && origin.host_str() == url.host_str()
                && origin.port_or_known_default() == url.port_or_known_default()
        })
    }

    pub(crate) fn authorize(&self, webview: &WebView, source: &WeberBridgeSource) -> bool {
        if source.frame != BrowsingContextId::from(webview.id())
            || !self.trusts_url(source.url.as_url())
            || self
                .committed
                .get()
                .is_some_and(|pipeline| pipeline != source.pipeline)
            || self
                .document
                .get()
                .is_some_and(|document| document.pipeline != source.pipeline)
        {
            return false;
        }
        self.grant(source.pipeline);
        true
    }

    fn grant(&self, pipeline: PipelineId) {
        if self.document.get().is_none() {
            self.document.set(Some(Document {
                pipeline,
                generation: self.generation.get(),
            }));
        }
    }

    /// Same-document history updates retain their pipelines and permissions.
    pub(crate) fn commit(&self, pipeline: PipelineId) -> bool {
        self.committed.set(Some(pipeline));
        if self
            .document
            .get()
            .is_some_and(|document| document.pipeline != pipeline)
        {
            self.document.set(None);
            self.generation.set(self.generation.get().wrapping_add(1));
            return true;
        }
        false
    }

    pub(crate) fn allows_navigation_action(&self, webview: &WebView, pipeline: PipelineId) -> bool {
        self.committed.get() == Some(pipeline)
            && webview
                .url()
                .as_ref()
                .is_some_and(|url| self.trusts_url(url))
    }

    pub(crate) fn document(&self) -> Option<Document> {
        self.document.get()
    }
}
