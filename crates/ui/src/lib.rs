//! Native GPUI views, interaction state, and error presentation for Magenta.
//!
//! [`MainView`] receives application workflows and injected [`MainServices`],
//! owns stream and view-task lifetimes, and coordinates conversation recovery.
//! [`init_settings`] and [`theme`] initialize appearance before view construction.
//! Concrete provider, database, and workspace adapters are wired by desktop.

mod app;
mod backend;
mod components;
mod error;
mod settings;
pub mod theme;

// Keep the extra interface icons explicit so the full Lucide catalog is not embedded.
gpui_kit::assets::icon_assets!(
    pub UiIcons,
    [
        AppWindow, Archive, ArchiveRestore, BookMarked, Bookmark, BookmarkPlus, Braces, CalendarDays, Clock, Columns2, Command,
        ChevronsDownUp, Circle, CircleAlert, CircleDot, CopyPlus, Download, Expand, FileDown, Files, FlaskConical, Focus, FolderMinus, FolderPlus, Folders,
        GitBranch, GitCommitHorizontal, GitCompare, GitFork, Image, Inbox, Layers, Locate, Lock,
        Lightbulb, ListChecks, ListFilter, ListTodo, MessageCircle, MessageCircleQuestionMark, MessageSquare,
        MessageSquarePlus, NotebookPen, PenLine, Pencil, Pin, PinOff, Quote, RotateCcw, Scale, ScanText, Send, Shrink,
        Sparkles, Star, TextWrap, Trash, X,
    ]
);

pub use self::app::{
    BubblewrapCapability, MainServices, MainView, WorkRuntimeReadiness, set_diagnostic_locations,
    set_project_room_profile,
};
pub use self::error::{
    ErrorPresentation, ErrorSeverity, MagentaError, Result, notification_for_error,
    provider_error_presentation,
};
pub use self::settings::{init as init_settings, set_active_backend};
