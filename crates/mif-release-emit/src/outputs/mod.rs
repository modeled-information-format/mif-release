//! The output modules and their registry. Each output is one file, copied
//! from [`template`], and one line in the list below.

use mif_release_core::Outputs;

/// Declares each output's module and builds the registry from the same
/// list, so an output is named in one place.
macro_rules! outputs {
    ($($module:ident :: $name:ident),+ $(,)?) => {
        $(pub mod $module;)+

        /// The outputs this build holds.
        pub fn registry() -> Outputs {
            Outputs::new()$(.with(Box::new($module::$name)))+
        }
    };
}

// One line for each output.
outputs! {
    graph::Graph,
    tables::Tables,
    vocab::Vocab,
    archimate::Archimate,
    policy::Policy,
    schema::Schema,
    knowledge::Knowledge,
}

pub mod template;
