use lasso::{Spur, ThreadedRodeo};
use std::sync::LazyLock;

static INTERNER: LazyLock<ThreadedRodeo<Spur>> = LazyLock::new(ThreadedRodeo::new);

pub fn intern(s: &str) -> Spur {
    INTERNER.get_or_intern(s)
}

pub fn resolve(spur: Spur) -> &'static str {
    INTERNER.resolve(&spur)
}
