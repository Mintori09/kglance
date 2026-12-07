use super::*;

impl crate::features::markdown::update::MarkdownHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }

    fn split_state_and_content(&mut self) -> (&mut KglanceState, Option<&PreviewData>) {
        (&mut self.state, self.current_content.as_ref())
    }

    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    fn shift_held(&self) -> bool {
        self.shift_held
    }

    fn record_read_position(&mut self) {
        self.record_read_position();
    }

    fn commit_config_change(&mut self, context: &str) {
        self.commit_config_change(context);
    }

    fn show_toast(&mut self, message: String) -> Task<Message> {
        self.show_toast(message)
    }

    fn close_file_tree(&mut self) {
        crate::app::update::file_tree::close_file_tree(self);
    }
}

impl crate::features::sheet::update::SheetHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }

    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    fn shift_held(&self) -> bool {
        self.shift_held
    }

    fn commit_config_change(&mut self, context: &str) {
        self.commit_config_change(context);
    }

    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message> {
        self.show_toast(message)
    }
}

impl crate::features::video::update::VideoHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn video(&self) -> Option<&iced_video_player::Video> {
        self.video.as_ref()
    }

    fn split_state_and_video(
        &mut self,
    ) -> (&mut KglanceState, Option<&mut iced_video_player::Video>) {
        (&mut self.state, self.video.as_mut())
    }
}

impl crate::features::model3d::update::Model3dHost for KglanceApp {
    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }
}

impl crate::features::audio::update::AudioHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn audio(&self) -> Option<&crate::features::audio::AudioPlayer> {
        self.audio.as_ref()
    }

    fn split_state_and_audio(
        &mut self,
    ) -> (
        &mut KglanceState,
        Option<&mut crate::features::audio::AudioPlayer>,
    ) {
        (&mut self.state, self.audio.as_mut())
    }
}

impl crate::features::comic::update::ComicHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn commit_config_change(&mut self, context: &str) {
        self.commit_config_change(context);
    }

    fn show_toast(&mut self, message: String) -> Task<Message> {
        self.show_toast(message)
    }
}

impl crate::features::json::update::JsonHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    fn commit_config_change(&mut self, context: &str) {
        self.commit_config_change(context);
    }

    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message> {
        self.show_toast(message)
    }

    fn sync_global_menu_context(&mut self) {
        KglanceApp::sync_global_menu_context(self);
    }
}

impl crate::features::pdf::update::PdfHost for KglanceApp {
    fn close_file_tree(&mut self) {
        crate::app::update::file_tree::close_file_tree(self);
    }

    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }

    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    fn record_read_position(&mut self) {
        self.record_read_position();
    }

    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message> {
        self.show_toast(message)
    }
}

impl crate::features::typst::update::TypstHost for KglanceApp {
    fn sync_global_menu_context(&mut self) {
        KglanceApp::sync_global_menu_context(self);
    }
}

impl crate::features::lightbox::ops::LightboxHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }
}

impl crate::features::epub::update::EpubHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }

    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }

    fn split_state_and_content_mut(&mut self) -> (&mut KglanceState, Option<&mut PreviewData>) {
        (&mut self.state, self.current_content.as_mut())
    }

    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    fn record_read_position(&mut self) {
        self.record_read_position();
    }

    fn close_file_tree(&mut self) {
        crate::app::update::file_tree::close_file_tree(self);
    }
}

impl crate::features::text::update::TextHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }
    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }
    fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }
    fn commit_config_change(&mut self, context: &str) {
        self.commit_config_change(context);
    }
    fn record_read_position(&mut self) {
        self.record_read_position();
    }
    fn show_toast(&mut self, message: impl Into<String>) -> Task<Message> {
        self.show_toast(message)
    }
    fn sync_global_menu(&mut self) {
        KglanceApp::sync_global_menu(self);
    }
    fn close_file_tree(&mut self) {
        crate::app::update::file_tree::close_file_tree(self);
    }
}

impl crate::features::image::update::ImageHost for KglanceApp {
    fn state(&self) -> &KglanceState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut KglanceState {
        &mut self.state
    }
    fn current_content(&self) -> Option<&PreviewData> {
        self.current_content.as_ref()
    }
    fn current_content_mut(&mut self) -> Option<&mut PreviewData> {
        self.current_content.as_mut()
    }
    fn sync_global_menu_context(&mut self) {
        KglanceApp::sync_global_menu_context(self);
    }
}
