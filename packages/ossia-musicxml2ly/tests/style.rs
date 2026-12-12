use super::*;

impl TextStyle {
    pub(crate) fn font_style(&self) -> Option<&str> {
        self.font_style.as_deref()
    }
    pub(crate) fn font_weight(&self) -> Option<&str> {
        self.font_weight.as_deref()
    }
    pub(crate) fn align_horizontal(&self) -> Option<&str> {
        self.align_horizontal.as_deref()
    }
    pub(crate) fn align_vertical(&self) -> Option<&str> {
        self.align_vertical.as_deref()
    }
    pub(crate) fn justify(&self) -> Option<&str> {
        self.justify.as_deref()
    }
}
