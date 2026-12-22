pub struct SlashCommand {
    pub name: &'static str,
    pub description: &'static str,
}

pub const COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "/models",
        description: "Cambiar el modelo de IA",
    },
    SlashCommand {
        name: "/clear",
        description: "Limpiar el historial del chat",
    },
    SlashCommand {
        name: "/mode",
        description: "Alternar entre Build, Plan y Shell",
    },
    SlashCommand {
        name: "/help",
        description: "Mostrar ayuda y atajos",
    },
    SlashCommand {
        name: "/thinking",
        description: "Permite mostrar el proceso de pensamiento del modelo",
    },
];

pub const MODELS: [&str; 4] = [
    "Claude Fable 5.2",
    "ChatGPT 6 Astra",
    "Gemini 4 Neon",
    "Meta Muse Wonder",
];
