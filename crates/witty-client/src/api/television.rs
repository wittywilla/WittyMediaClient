//! What a television's card says is set now, and the server's addresses on the home network.

use witty_client_api::types::TvSummary;

use super::Api;

impl Api {
    /// The lines of a page's settings as they are now. The summary `none` has only the addresses.
    pub fn tv_summary(&self, id: &str) -> Result<TvSummary, String> {
        self.call(async |client| client.get_tv_summary(id).await)
    }
}
