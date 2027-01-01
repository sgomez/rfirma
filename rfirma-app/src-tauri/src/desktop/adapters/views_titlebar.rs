//! Lo que cruza con la barra de título nativa: el estado que manda la ventana y la acción que le vuelve.

use serde::{Deserialize, Serialize};

use crate::crossing::crossing;

crossing! {
    /// El control de la barra de título nativa que se ha pulsado.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(tag = "action", rename_all = "camelCase")]
    pub enum TitlebarActionView {
        Open,
        Status,
        Preferences,
        Feedback,
        About,
        ClearRecents,
        MassSigningFolder,
        Recent { path: String },
        OpenLink,
        OpenRound { id: String },
        RemoveRound { id: String },
    }
}

crossing! {
    /// Las etiquetas de la barra de título nativa, ya traducidas por la ventana.
    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TitlebarLabelsView {
        /// Texto del botón de abrir.
        pub open: String,
        /// Tooltip del botón de abrir, con su atajo.
        pub open_tooltip: String,
        /// Tooltip y nombre accesible del botón de aviso.
        pub warning: String,
        /// Tooltip y nombre accesible del botón del menú.
        pub menu: String,
        /// Entrada del estado de rFirma.
        pub status: String,
        /// Entrada de Preferencias.
        pub preferences: String,
        /// Entrada de comentarios y ayuda.
        pub feedback: String,
        /// Entrada de «Acerca de».
        pub about: String,
        /// Rótulo de la sección de recientes.
        pub recents: String,
        /// Entrada que vacía la lista de recientes.
        pub clear_recents: String,
        /// Sufijo de un reciente que ya no está en disco.
        pub not_found: String,
        /// Tooltip y nombre accesible de la flecha del botón de abrir.
        pub open_menu: String,
        /// Rótulo de la sección de la Firma en lote.
        pub mass_signing: String,
        /// Entrada que elige una carpeta para la Firma en lote.
        pub mass_signing_folder: String,
    }
}

crossing! {
    /// Un reciente de la barra de título nativa, con lo que pinta su entrada.
    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TitlebarRecentView {
        /// Ruta que la ventana recibe al elegirlo.
        pub path: String,
        /// Nombre del documento.
        pub name: String,
        /// Ruta de la carpeta que lo contiene, si la ventana la manda.
        #[serde(default)]
        pub location: Option<String>,
        /// Si el documento está firmado.
        pub signed: bool,
        /// Si el fichero se sigue encontrando.
        pub found: bool,
    }
}

crossing! {
    /// Una firma conjunta de la barra de título nativa, con lo que pinta su fila.
    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TitlebarRoundView {
        /// Identificador que la ventana recibe al abrirla o quitarla.
        pub id: String,
        /// Nombre del documento.
        pub name: String,
        /// Cómo va, ya traducido.
        pub status: String,
        /// Si espera la firma de la persona.
        pub awaits_you: bool,
        /// Si ha cambiado desde la última vez que se abrió.
        pub news: bool,
        /// Si sale atenuada y no se abre.
        pub dimmed: bool,
        /// Si se puede quitar de la lista.
        pub removable: bool,
    }
}

crossing! {
    /// Las entradas «PDF…», «Carpeta…» y «Enlace…» del botón de abrir y las firmas conjuntas que las siguen.
    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TitlebarOpenEntriesView {
        /// Entrada que abre un PDF.
        pub pdf: String,
        /// Entrada que elige una carpeta.
        pub folder: String,
        /// Entrada que abre un enlace pegado.
        pub link: String,
        /// Rótulo de la sección de firmas conjuntas.
        pub rounds_heading: String,
        /// Tooltip y nombre accesible de la × de una fila.
        pub remove_round: String,
        /// Lo que anuncia el punto de una fila.
        pub round_news: String,
        /// Las firmas conjuntas, en el orden en que se pintan.
        pub rounds: Vec<TitlebarRoundView>,
    }
}

crossing! {
    /// El estado completo de la barra de título nativa que manda la ventana.
    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TitlebarStateView {
        /// Si se ve el botón de abrir.
        pub open_visible: bool,
        /// Si se ve el botón de aviso.
        pub warning_visible: bool,
        /// Las etiquetas ya traducidas.
        pub labels: TitlebarLabelsView,
        /// Los recientes, del más nuevo al más viejo.
        pub recents: Vec<TitlebarRecentView>,
        /// Las entradas nuevas del botón de abrir, si la ventana las manda.
        #[serde(default)]
        pub open_entries: Option<TitlebarOpenEntriesView>,
    }
}
