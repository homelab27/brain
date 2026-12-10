//! Registro único de acciones para la ayuda y la paleta de comandos.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    Help,
    Palette,
    Theme,
    SectionItems,
    SectionSearch,
    SectionSessions,
    SectionHealth,
    Search,
    Capture,
    Edit,
    Tags,
    Archive,
    Reload,
    NextTab,
    PrevTab,
    NextItem,
    PrevItem,
    ToggleArchived,
    RunDoctor,
}

#[derive(Debug, Clone, Copy)]
pub struct ActionSpec {
    pub action: Action,
    pub label: &'static str,
    pub keys: &'static str,
    pub category: &'static str,
    pub write: bool,
}

pub const ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        action: Action::Search,
        label: "Buscar en el brain",
        keys: "/",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::SectionItems,
        label: "Ir a conocimiento",
        keys: "1",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::SectionSearch,
        label: "Ir a búsqueda",
        keys: "2",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::SectionSessions,
        label: "Ir a sesiones",
        keys: "3",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::SectionHealth,
        label: "Ir a salud",
        keys: "4",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::NextItem,
        label: "Siguiente item",
        keys: "n",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::PrevItem,
        label: "Item anterior",
        keys: "N",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::NextTab,
        label: "Pestaña siguiente",
        keys: "]",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::PrevTab,
        label: "Pestaña anterior",
        keys: "[",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::Reload,
        label: "Recargar vista",
        keys: "R",
        category: "Navegar",
        write: false,
    },
    ActionSpec {
        action: Action::ToggleArchived,
        label: "Mostrar archivados",
        keys: "A",
        category: "Filtros",
        write: false,
    },
    ActionSpec {
        action: Action::Capture,
        label: "Capturar conocimiento",
        keys: "c",
        category: "Escribir",
        write: true,
    },
    ActionSpec {
        action: Action::Edit,
        label: "Editar item",
        keys: "e",
        category: "Escribir",
        write: true,
    },
    ActionSpec {
        action: Action::Tags,
        label: "Gestionar etiquetas",
        keys: "T",
        category: "Escribir",
        write: true,
    },
    ActionSpec {
        action: Action::Archive,
        label: "Archivar item",
        keys: "a",
        category: "Escribir",
        write: true,
    },
    ActionSpec {
        action: Action::RunDoctor,
        label: "Ejecutar doctor",
        keys: "D",
        category: "Salud",
        write: true,
    },
    ActionSpec {
        action: Action::Theme,
        label: "Cambiar tema",
        keys: "t",
        category: "Interfaz",
        write: false,
    },
    ActionSpec {
        action: Action::Palette,
        label: "Paleta de comandos",
        keys: "Ctrl+K",
        category: "Interfaz",
        write: false,
    },
    ActionSpec {
        action: Action::Help,
        label: "Ayuda y atajos",
        keys: "?",
        category: "Interfaz",
        write: false,
    },
    ActionSpec {
        action: Action::Quit,
        label: "Salir",
        keys: "q",
        category: "Interfaz",
        write: false,
    },
];

pub fn spec(action: Action) -> Option<&'static ActionSpec> {
    ACTIONS.iter().find(|spec| spec.action == action)
}

pub fn label(action: Action) -> &'static str {
    spec(action).map(|spec| spec.label).unwrap_or("Acción")
}

pub fn is_write(action: Action) -> bool {
    spec(action).map(|spec| spec.write).unwrap_or(false)
}

pub fn help_lines() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut categories: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
    for spec in ACTIONS {
        let line = spec.keys;
        match categories
            .iter_mut()
            .find(|(name, _)| *name == spec.category)
        {
            Some((_, lines)) => lines.push(line),
            None => categories.push((spec.category, vec![line])),
        }
    }
    categories
}

pub fn palette_entries() -> &'static [ActionSpec] {
    ACTIONS
}
