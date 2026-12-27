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
        User, Diff, ArrowUp, ArrowUpRight, ArrowUpLeft, FileDiff, Ghost, MessageSquareText, SlidersHorizontal, SquarePen, ShieldAlert, AppWindow, Archive, ArchiveRestore, ArrowDownUp, ArrowLeft, ArrowLeftRight, BookMarked, Bookmark, BookmarkPlus, Braces, CalendarDays, ChartColumn, Clock, Columns2, Command,
        ChevronLeft, ChevronRight, ChevronsDownUp, Circle, CircleAlert, CircleDot, CopyPlus, Download, Expand, FileDown, FileText, Files, FlaskConical, Focus, FolderMinus, FolderPlus, Folders,
        GitBranch, GitCommitHorizontal, GitCompare, GitFork, Image, Inbox, Kanban, Layers, List, Locate, Lock,
        Lightbulb, ListChecks, ListFilter, ListTodo, MessageCircle, MessageCircleQuestionMark, MessageSquare,
        MessageSquarePlus, MessageSquareQuote, Maximize2, Minimize2, NotebookPen, PenLine, Pencil, Pin, PinOff, Quote, RotateCcw, Rows2, Scale, ScanText, Send, Shrink,
        Sparkles, Star, Terminal, TextWrap, Trash, Wrench, X,
    ]
);

pub use self::app::{
    BubblewrapCapability, MainServices, MainView, WorkRuntimeReadiness, set_coding_agent_profile,
    set_diagnostic_locations, set_project_room_profile,
};
pub use self::error::{
    ErrorPresentation, ErrorSeverity, MagentaError, Result, notification_for_error,
    provider_error_presentation,
};
pub use self::settings::{init as init_settings, set_active_backend};
