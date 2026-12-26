//! Built-in UI messages. Every row of `MESSAGES` holds the first five languages;
//! the array length enforces complete rows at compile time. Each further language
//! has a file in `locales/`, paired with it in `ADDITIONAL`; a test checks that it
//! has every key. English source messages are stable lookup keys. Only authored UI
//! text is translated: never pass names, song metadata, lyrics, or device names
//! to `tr`.
use rsing_library::Language;
use std::{cell::Cell, collections::HashMap, sync::OnceLock};
thread_local! { static ACTIVE: Cell<Language> = const { Cell::new(Language::English) }; }
/// Activate on the UI thread at startup and when the saved setting changes.
pub fn set_language(language: Language) {
    ACTIVE.set(language);
    rsing_render::text::set_text_language(language.code());
}
/// Return the language active on the current UI thread.
pub fn language() -> Language {
    ACTIVE.get()
}
/// Borrow a built-in translation, falling back to the source for unknown keys.
pub fn tr(source: &str) -> &str {
    translate(ACTIVE.get(), source)
}
pub fn translate(language: Language, source: &str) -> &str {
    static INDEX: OnceLock<HashMap<&'static str, [&'static str; Language::ALL.len()]>> =
        OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut index: HashMap<_, _> = MESSAGES
            .iter()
            .map(|row| {
                let mut values = [""; Language::ALL.len()];
                values[..5].copy_from_slice(row);
                (row[0], values)
            })
            .collect();
        for (language, catalog) in ADDITIONAL {
            for (key, value) in *catalog {
                index.get_mut(key).expect("known catalog key")[*language as usize] = value;
            }
        }
        index
    });
    index
        .get(source)
        .map_or(source, |row| row[language as usize])
}
/// Replace named arguments in one pass, without interpreting argument contents.
pub fn message(source: &str, args: &[(&str, String)]) -> String {
    let mut rest = tr(source);
    let mut out = String::new();
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}').map(|i| start + i) else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &rest[start + 1..end];
        if let Some((_, value)) = args.iter().find(|(key, _)| *key == name) {
            out.push_str(value);
        } else {
            out.push_str(&rest[start..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}
/// Two translated sentences behind each other. After a full stop of Chinese and
/// Japanese there is no space, because it is as wide as a letter.
pub fn sentences(first: &str, second: &str) -> String {
    let space = if first.ends_with('。') { "" } else { " " };
    format!("{first}{space}{second}")
}
pub fn numbered(source: &str, n: usize) -> String {
    message(source, &[("n", n.to_string())])
}
const MESSAGES: &[[&str; 5]] = &[
    ["Damaged settings were reset. A backup was kept.", "Beschädigte Einstellungen wurden zurückgesetzt. Eine Sicherung bleibt erhalten.", "Se restablecieron los ajustes dañados. Se guardó una copia.", "Les réglages endommagés ont été réinitialisés. Une copie a été conservée.", "Impostazioni danneggiate ripristinate. È stata conservata una copia."],
    ["A result could not be saved.", "Ein Ergebnis konnte nicht gespeichert werden.", "No se pudo guardar un resultado.", "Un résultat n’a pas pu être enregistré.", "Impossibile salvare un risultato."],
    ["Skip", "Überspringen", "Saltar", "Passer", "Salta"],
    ["Noise gate", "Rauschschwelle", "Umbral de ruido", "Seuil de bruit", "Soglia rumore"],
    ["Mic delay", "Mikrofonverzögerung", "Retardo del micro", "Retard du micro", "Ritardo microfono"],
    ["Sounds below the mark count as silence. Raise it if music from the loudspeakers scores points, lower it if quiet singing is not recognized.", "Was leiser ist als die Marke, gilt als Stille. Erhöhe den Wert, wenn Musik aus den Lautsprechern Punkte bringt. Senke ihn, wenn leises Singen nicht erkannt wird.", "Lo que suene más bajo que la marca cuenta como silencio. Aumenta el valor si la música de los altavoces da puntos y redúcelo si no se reconoce tu voz cuando cantas bajito.", "Les sons plus faibles que le repère comptent comme du silence. Augmente la valeur si la musique des haut-parleurs rapporte des points, baisse-la si le chant à voix basse n’est pas reconnu.", "Ciò che è più debole del segno conta come silenzio. Aumenta il valore se la musica degli altoparlanti dà punti, riducilo se il canto a bassa voce non viene riconosciuto."],
    ["Every voice reaches the game a little late, over Bluetooth even more. Raise this if your voice appears too late on the notes, lower it if it appears too early.", "Jede Stimme kommt etwas verspätet im Spiel an, über Bluetooth noch später. Erhöhe den Wert, wenn deine Stimme zu spät auf den Noten erscheint. Senke ihn, wenn sie zu früh erscheint.", "La voz siempre llega al juego un poco tarde, y por Bluetooth aún más. Aumenta el valor si tu voz aparece demasiado tarde sobre las notas y redúcelo si aparece demasiado pronto.", "La voix arrive toujours dans le jeu avec un peu de retard, encore plus en Bluetooth. Augmente la valeur si ta voix apparaît trop tard sur les notes, baisse-la si elle apparaît trop tôt.", "La voce arriva sempre al gioco con un po’ di ritardo, ancora di più via Bluetooth. Aumenta il valore se la tua voce appare troppo tardi sulle note, riducilo se appare troppo presto."],
    ["Perfect line!", "Perfekte Zeile!", "¡Frase perfecta!", "Phrase parfaite !", "Frase perfetta!"],
    ["Great!", "Super!", "¡Genial!", "Super !", "Fantastico!"],
    ["Good!", "Gut!", "¡Bien!", "Bien !", "Bene!"],
    ["Notes", "Noten", "Notas", "Notes", "Note"],
    ["Golden notes", "Goldene Noten", "Notas doradas", "Notes dorées", "Note dorate"],
    ["Line bonus", "Zeilenbonus", "Bono de frase", "Bonus de phrase", "Bonus frase"],
    ["New record!", "Neuer Rekord!", "¡Nuevo récord!", "Nouveau record !", "Nuovo record!"],
    ["This song can't be played. Choose another song.", "Dieser Song kann nicht gespielt werden. Wähle einen anderen Song.", "Esta canción no se puede reproducir. Elige otra canción.", "Cette chanson ne peut pas être lue. Choisis-en une autre.", "Questa canzone non può essere riprodotta. Scegline un'altra."],
    ["This song can't be played. Draw another one without a joker.", "Dieser Song kann nicht gespielt werden. Ziehe ohne Joker einen neuen.", "Esta canción no se puede reproducir. Sortea otra sin gastar comodín.", "Cette chanson ne peut pas être lue. Tires-en une autre sans joker.", "Questa canzone non può essere riprodotta. Sorteggiane un'altra senza jolly."],
    ["Nicely sung!", "Schön gesungen!", "¡Bien cantado!", "Bien chanté !", "Ben cantato!"],
    ["There is more in you!", "Da geht noch mehr!", "¡Puedes dar más!", "Tu peux faire mieux !", "Puoi dare di più!"],
    ["The stage is still waiting for you.", "Die Bühne wartet noch auf dich.", "El escenario aún te espera.", "La scène t’attend encore.", "Il palco ti aspetta ancora."],
    ["Canti believes in you!", "Canti glaubt an dich!", "¡Canti cree en ti!", "Canti croit en toi !", "Canti crede in te!"],
    ["You all made it shine.", "Ihr habt die Bühne gerockt.", "Habéis brillado.", "Vous avez brillé.", "Avete brillato."],
    ["Nicely sung, everyone!", "Das habt ihr schön gesungen!", "¡Habéis cantado bien!", "Vous avez bien chanté !", "Avete cantato bene!"],
    ["Together you can do even more!", "Zusammen geht noch mehr!", "¡Juntos podéis dar más!", "Ensemble, vous pouvez faire mieux !", "Insieme potete dare di più!"],
    ["The stage is still waiting for you all.", "Die Bühne wartet noch auf euch.", "El escenario aún os espera.", "La scène vous attend encore.", "Il palco vi aspetta ancora."],
    ["Canti cheers you all on!", "Canti jubelt euch zu!", "¡Canti os anima!", "Canti vous encourage tous !", "Canti fa il tifo per voi!"],
    ["Canti believes in you all!", "Canti glaubt an euch!", "¡Canti cree en vosotros!", "Canti croit en vous !", "Canti crede in voi!"],
    ["Silence can be art, too.", "Stille kann ja auch Kunst sein.", "El silencio también es un arte.", "Le silence aussi est un art.", "Anche il silenzio è un’arte."],
    ["Perfect harmony, in total silence.", "Perfekte Harmonie – beim Schweigen.", "Armonía perfecta… en silencio.", "Harmonie parfaite… en silence.", "Armonia perfetta… in silenzio."],
    ["Canti is still waiting for the first note.", "Canti wartet noch auf den ersten Ton.", "Canti aún espera la primera nota.", "Canti attend encore la première note.", "Canti aspetta ancora la prima nota."],
    ["Microphone not working", "Mikrofon funktioniert nicht", "El micrófono no funciona", "Le micro ne fonctionne pas", "Il microfono non funziona"],
    ["Microphone is muted", "Mikrofon ist stumm", "Micrófono silenciado", "Micro coupé", "Microfono silenziato"],
    ["Only silence arrives. Check the mute switch on the microphone, and the input volume and microphone permission in the system settings.", "Es kommt nur Stille an. Prüfe den Stummschalter am Mikrofon und in den Systemeinstellungen die Eingangslautstärke und den Mikrofonzugriff.", "Solo llega silencio. Revisa el botón de silencio del micrófono y, en los ajustes del sistema, el volumen de entrada y el acceso al micrófono.", "Le jeu ne reçoit que du silence. Vérifie le bouton de sourdine du micro et, dans les réglages du système, le volume d’entrée et l’accès au micro.", "Arriva solo silenzio. Controlla il tasto muto del microfono e, nelle impostazioni di sistema, il volume di ingresso e l’accesso al microfono."],
    ["This song's audio can't be played. Choose another song.", "Der Ton dieses Songs lässt sich nicht abspielen. Wähle einen anderen Song.", "No se puede reproducir el audio. Elige otra canción.", "Impossible de lire l’audio. Choisis une autre chanson.", "Impossibile riprodurre l’audio. Scegli un altro brano."],
    ["Motion", "Bewegung", "Movimiento", "Mouvement", "Movimento"],
    ["Reduced", "Reduziert", "Reducido", "Réduit", "Ridotto"],
    ["Normal", "Normal", "Normal", "Normal", "Normale"],
    ["Vivid", "Lebhaft", "Intenso", "Vif", "Vivace"],
    ["Beat bob", "Taktwippen", "Al ritmo", "En rythme", "A ritmo"],
    ["Count in", "Einzählen", "Dar entrada", "Départ", "Contare"],
    ["Joy jump", "Freudensprung", "Salto de alegría", "Saut de joie", "Salto di gioia"],
    ["Bow", "Verbeugung", "Reverencia", "Révérence", "Inchino"],
    ["Encourage", "Aufmuntern", "Animar", "Encourager", "Incoraggiare"],
    ["Peek and wave", "Lugen & winken", "Mirar y saludar", "Coucou", "Cucù e saluto"],
    ["Stumble", "Stolpern", "Tropezar", "Trébucher", "Inciampare"],
    ["Sneeze", "Niesen", "Estornudar", "Éternuer", "Starnutire"],
    ["Chase spark", "Funkenjagd", "Cazar chispa", "Chasse étincelle", "Caccia scintilla"],
    ["Sleep", "Schlafen", "Dormir", "Dormir", "Dormire"],
    ["Wake up", "Aufwachen", "Despertar", "Se réveiller", "Svegliarsi"],
    ["Air guitar", "Luftgitarre", "Guitarra aérea", "Air guitare", "Chitarra immaginaria"],
    ["Victory lap", "Ehrenrunde", "Vuelta de honor", "Tour d’honneur", "Giro d’onore"],
    ["Canti brings the fire. You bring the voice.", "Canti bringt das Feuer. Du die Stimme.", "Canti pone el fuego. Tú, la voz.", "Canti apporte le feu. Toi, la voix.", "Canti porta il fuoco. Tu, la voce."],
    ["Canti is ready. Are you?", "Canti ist bereit. Du auch?", "Canti está listo. ¿Y tú?", "Canti est prêt. Et toi ?", "Canti è pronto. E tu?"],
    ["Program, texts and pictures made with AI", "Programm, Texte und Bilder mit KI erstellt", "Programa, textos e imágenes creados con IA", "Programme, textes et images créés avec l’IA", "Programma, testi e immagini creati con l’IA"],
    ["Canti cheers you on!", "Canti jubelt dir zu!", "¡Canti te anima!", "Canti t’encourage !", "Canti fa il tifo per te!"],
    ["Free choice", "Freie Wahl", "Libre elección", "Choix libre", "Scelta libera"],
    ["Your songs. Your medley.", "Deine Songs. Dein Medley.", "Tus canciones. Tu medley.", "Tes chansons. Ton medley.", "I tuoi brani. Il tuo medley."],
    ["Build your own queue · up to 10 songs", "Stelle deine Liste zusammen · bis zu 10 Songs", "Crea tu lista · hasta 10 canciones", "Crée ta sélection · jusqu’à 10 chansons", "Crea la tua lista · fino a 10 brani"],
    ["Random medleys", "Zufällige Medleys", "Medleys aleatorios", "Medleys aléatoires", "Medley casuali"],
    ["Let the music surprise you", "Lass dich überraschen", "Déjate sorprender", "Laisse-toi surprendre", "Lasciati sorprendere"],
    ["Your queue · {n}/10", "Deine Liste · {n}/10", "Tu lista · {n}/10", "Ta sélection · {n}/10", "La tua lista · {n}/10"],
    ["Enter adds the selected song", "Enter reiht den Song ein", "Intro añade la canción", "Entrée ajoute la chanson", "Invio aggiunge il brano"],
    ["Choose songs for your medley", "Wähle Songs für dein Medley", "Elige canciones para tu medley", "Choisis tes chansons", "Scegli i brani per il medley"],
    ["Queue full · select an entry to remove", "Liste voll · Eintrag zum Entfernen wählen", "Lista llena · elige un tema para quitar", "Liste pleine · choisir un titre à retirer", "Lista piena · scegli un brano da rimuovere"],
    ["Select an entry to remove it", "Eintrag zum Entfernen auswählen", "Selecciona un tema para quitarlo", "Choisir un titre pour le retirer", "Seleziona un brano per rimuoverlo"],
    ["Sing now", "Jetzt lossingen", "Cantar ahora", "Chanter maintenant", "Canta ora"],
    ["F9: sing now", "F9: jetzt lossingen", "F9: cantar", "F9 : chanter", "F9: canta"],

    ["Auto medley: {duration}", "Automatisches Medley: {duration}", "Medley automático: {duration}", "Medley automatique : {duration}", "Medley automatico: {duration}"],
    ["Tagged medley: {duration}", "Medley aus Tags: {duration}", "Medley definido: {duration}", "Medley défini : {duration}", "Medley definito: {duration}"],
    ["Loading medley…", "Medley wird geladen…", "Cargando medley…", "Chargement du medley…", "Caricamento medley…"],
    ["Enter add to queue", "Enter einreihen", "Intro añadir a cola", "Entrée ajouter", "Invio aggiungi"],
    ["Medley round · {n} songs · average score", "Medley-Runde · {n} Songs · Durchschnitt", "Ronda medley · {n} canciones · promedio", "Manche medley · {n} chansons · moyenne", "Turno medley · {n} brani · media"],
    ["Medley", "Medley", "Medley", "Medley", "Medley"],
    ["Clear queue", "Warteschlange leeren", "Vaciar cola", "Vider la sélection", "Svuota coda"],
    ["Medley scores are shown for this round only", "Medley-Wertungen gelten nur für diese Runde", "Las puntuaciones de medley son solo para esta ronda", "Les scores du medley concernent cette manche uniquement", "I punteggi medley valgono solo per questo turno"],
    ["No suitable medley songs found", "Keine geeigneten Medley-Songs gefunden", "No hay canciones aptas para medley", "Aucune chanson adaptée au medley", "Nessun brano adatto al medley"],
    ["Medley unavailable. Choose another song or retry.", "Medley nicht verfügbar. Anderen Song wählen oder erneut versuchen.", "Medley no disponible. Elige otra canción o reintenta.", "Medley indisponible. Choisis une autre chanson ou réessaie.", "Medley non disponibile. Scegli un altro brano o riprova."],

    ["Tab / arrows: select · Enter: activate · Esc / right-click: settings", "Tab / Pfeile: Auswahl · Enter: aktivieren · Esc / Rechtsklick: Einstellungen", "Tab / flechas: seleccionar · Intro: activar · Esc / clic derecho: ajustes", "Tab / flèches : choisir · Entrée : activer · Échap / clic droit : paramètres", "Tab / frecce: seleziona · Invio: attiva · Esc / clic destro: impostazioni"],
    ["Loading model…", "Modell wird geladen…", "Cargando modelo…", "Chargement du modèle…", "Caricamento modello…"],
    ["Model could not be loaded", "Modell konnte nicht geladen werden", "No se pudo cargar el modelo", "Impossible de charger le modèle", "Impossibile caricare il modello"],
    ["Reset view", "Ansicht zurücksetzen", "Restablecer vista", "Réinitialiser la vue", "Ripristina vista"],
    ["Zoom out", "Verkleinern", "Alejar", "Éloigner", "Allontana"],
    ["Zoom in", "Vergrößern", "Acercar", "Rapprocher", "Avvicina"],
    ["Orbit right", "Ansicht rechts", "Girar derecha", "Tourner à droite", "Ruota a destra"],
    ["Orbit left", "Ansicht links", "Girar izquierda", "Tourner à gauche", "Ruota a sinistra"],
    ["Restart", "Neustart", "Reiniciar", "Recommencer", "Ricomincia"],
    ["Fire", "Feuer speien", "Escupir fuego", "Cracher du feu", "Sputa fuoco"],
    ["Fly", "Fliegen", "Volar", "Voler", "Vola"],
    ["Walk", "Laufen", "Caminar", "Marcher", "Cammina"],
    ["Idle", "Ruhe", "Reposo", "Repos", "Riposo"],
    ["Meet Canti", "Lerne Canti kennen", "Conoce a Canti", "Rencontre Canti", "Conosci Canti"],
    ["Delete profile", "Profil löschen", "Eliminar perfil", "Supprimer le profil", "Elimina profilo"],
    ["Delete profile?", "Profil löschen?", "¿Eliminar perfil?", "Supprimer le profil ?", "Eliminare il profilo?"],
    ["The profile disappears from player selection. All statistics are kept.", "Das Profil verschwindet aus der Spielerauswahl. Alle Statistiken bleiben erhalten.", "El perfil desaparece de la selección. Se conservan todas las estadísticas.", "Le profil disparaît de la sélection. Toutes les statistiques sont conservées.", "Il profilo scompare dalla selezione. Tutte le statistiche restano."],
    ["Choose a profile to delete. Statistics are kept.", "Wähle ein Profil zum Löschen. Die Statistiken bleiben erhalten.", "Elige un perfil para eliminar. Las estadísticas se conservan.", "Choisis un profil à supprimer. Les statistiques restent.", "Scegli un profilo da eliminare. Le statistiche restano."],
    ["Done", "Fertig", "Listo", "Terminé", "Fatto"],

    ["Personal score overview", "Persönliche Bestleistungen", "Puntuaciones personales", "Scores personnels", "Punteggi personali"],
    ["{songs} voices on stage · {parties} Challenges completed", "{songs} Gesangsauftritte · {parties} Challenges abgeschlossen", "{songs} actuaciones · {parties} Challenges completados", "{songs} prestations · {parties} Challenges terminés", "{songs} esibizioni · {parties} Challenge completati"],
    ["Song records", "Songrekorde", "Récords por canción", "Records par chanson", "Record per brano"],
    ["Singing stars", "Aktivste Spieler", "Estrellas del canto", "Nos voix stars", "Stelle del canto"],
    ["History", "Verlauf", "Historial", "Historique", "Cronologia"],
    ["Your voices. Your songs. Your best moments.", "Eure Stimmen. Eure Songs. Eure schönsten Momente.", "Vuestras voces. Vuestras canciones. Vuestros mejores momentos.", "Vos voix. Vos chansons. Vos meilleurs moments.", "Le vostre voci. Le vostre canzoni. I vostri momenti più belli."],
    ["One song, one record. Who set the bar?", "Ein Song, ein Rekord. Wer hat ihn aufgestellt?", "Una canción, un récord. ¿Quién lo consiguió?", "Une chanson, un record. Qui a placé la barre ?", "Una canzone, un record. Chi lo ha stabilito?"],
    ["Personal bests by difficulty. Every voice can shine.", "Persönliche Bestleistungen je Schwierigkeit. Jede Stimme zählt.", "Mejores marcas por dificultad. Cada voz puede brillar.", "Records personnels par difficulté. Chaque voix peut briller.", "Record personali per difficoltà. Ogni voce può brillare."],
    ["The songs you keep coming back to.", "Diese Songs gehen immer.", "Las canciones que siempre queréis repetir.", "Les chansons que vous aimez retrouver.", "Le canzoni che amate ricantare."],
    ["Every song counts. Meet your most active singers.", "Jeder Song zählt. Wer singt am häufigsten?", "Cada canción cuenta. ¿Quién canta más?", "Chaque chanson compte. Qui chante le plus ?", "Ogni canzone conta. Chi canta di più?"],
    ["Great rounds. Shared victories.", "Starke Runden. Gemeinsame Siege.", "Grandes rondas. Victorias compartidas.", "De belles manches. Des victoires partagées.", "Grandi sfide. Vittorie condivise."],
    ["Every session has a story. Find yours here.", "Jede Runde hat ihre Geschichte. Hier findet ihr eure.", "Cada sesión tiene su historia. Encuentra la tuya.", "Chaque session a son histoire. Retrouvez la vôtre.", "Ogni sessione ha una storia. Ritrova la tua."],
    ["Search songs or singers", "Song oder Name suchen", "Buscar canción o cantante", "Chercher une chanson ou une voix", "Cerca canzone o cantante"],
    ["Hide filters", "Filter zuklappen", "Ocultar filtros", "Masquer les filtres", "Nascondi filtri"],
    ["Filters", "Filter", "Filtros", "Filtres", "Filtri"],
    ["Reset filters", "Filter zurücksetzen", "Restablecer filtros", "Réinitialiser les filtres", "Azzera filtri"],
    ["Selected player", "Spieler gefiltert", "Jugador seleccionado", "Joueur sélectionné", "Giocatore selezionato"],
    ["Explore your singing history", "Eure letzten Gesangsmomente ansehen", "Ver vuestro historial de canto", "Retrouver vos moments de chant", "Rivedi i vostri momenti di canto"],
    ["Most sung song", "Dauerbrenner", "La más cantada", "La favorite", "La più cantata"],
    ["Most active singer", "Mikrofonheld", "La voz más activa", "La voix la plus active", "La voce più attiva"],
    ["Highest score", "Punkterekord", "Mayor puntuación", "Meilleur score", "Punteggio più alto"],
    ["Completed songs", "Songs gesungen", "Canciones completas", "Chansons chantées", "Canzoni cantate"],
    ["Your next song starts the story.", "Euer nächster Song macht den Anfang.", "Vuestra próxima canción inicia la historia.", "Votre prochaine chanson ouvre le bal.", "La prossima canzone dà inizio alla storia."],
    ["Discover favorite songs", "Alle Lieblingssongs ansehen", "Ver las canciones favoritas", "Voir les chansons favorites", "Scopri le canzoni preferite"],
    ["Meet your singing stars", "Aktivste Spieler ansehen", "Ver las estrellas del canto", "Voir les voix stars", "Scopri le stelle del canto"],
    ["Explore song records", "Alle Songrekorde ansehen", "Ver los récords por canción", "Voir les records par chanson", "Scopri i record per brano"],
    ["Completed songs count here. Unfinished sessions stay in History.", "Hier zählen fertig gesungene Songs. Unbeendete Runden findet ihr im Verlauf.", "Aquí cuentan las canciones completas. Las sesiones sin terminar están en el historial.", "Les chansons terminées comptent ici. Les sessions inachevées restent dans l’historique.", "Qui contano le canzoni completate. Le sessioni interrotte restano nella cronologia."],
    ["{n} results", "{n} Ergebnisse", "{n} resultados", "{n} résultats", "{n} risultati"],
    ["No matches yet. Try resetting your filters.", "Keine Treffer. Setzt die Filter zurück und schaut noch mal.", "Sin resultados. Prueba a restablecer los filtros.", "Aucun résultat. Essayez de réinitialiser les filtres.", "Nessun risultato. Prova ad azzerare i filtri."],

    ["Arrows / Tab: choose · Enter: select · Esc: standings", "Pfeile / Tab: wählen · Enter: los · Esc: Rangliste", "Flechas / Tab: elegir · Intro: seleccionar · Esc: clasificación", "Flèches / Tab : choisir · Entrée : valider · Échap : classement", "Frecce / Tab: scegli · Invio: conferma · Esc: classifica"],
    ["Left/Right: category · Up/Down: choose · Enter: done", "←/→: Kategorie · ↑/↓: wählen · Enter: fertig", "←/→: categoría · ↑/↓: elegir · Intro: listo", "←/→ : catégorie · ↑/↓ : choisir · Entrée : terminer", "←/→: categoria · ↑/↓: scegli · Invio: fine"],
    ["Back to the song", "Zurück zum Song", "Volver a la canción", "Retour à la chanson", "Torna alla canzone"],
    ["The stage is waiting for you.", "Die Bühne wartet auf euch.", "El escenario os espera.", "La scène vous attend.", "Il palco vi aspetta."],
    ["The spotlight so far", "So steht’s bei euch", "Así va el espectáculo", "Où en est le spectacle ?", "Come sta andando?"],
    ["What a show!", "Was für ein Auftritt!", "¡Qué espectáculo!", "Quel spectacle !", "Che spettacolo!"],
    ["Let's sing!", "Jetzt singen!", "¡A cantar!", "Chantons !", "Cantiamo!"],
    ["Another song · 1 joker", "Anderer Song · 1 Joker", "Otra canción · 1 comodín", "Autre chanson · 1 joker", "Altra canzone · 1 jolly"],
    ["Jokers", "Joker", "Comodines", "Jokers", "Jolly"],
    ["{name} picks the song", "{name} wählt den Song", "{name} elige la canción", "{name} choisit la chanson", "{name} sceglie la canzone"],
    ["Choose a category, then draw your song.", "Kategorie wählen, Song ziehen und los!", "Elige una categoría y sortea una canción.", "Choisis une catégorie, puis tire une chanson.", "Scegli una categoria, poi estrai una canzone."],
    ["Your next song is a surprise.", "Lasst euch überraschen!", "La próxima canción es una sorpresa.", "Votre prochaine chanson est une surprise.", "La prossima canzone è una sorpresa."],
    ["Let's go!", "Los geht’s!", "¡Vamos!", "C’est parti !", "Si parte!"],
    ["Two microphones. One shared stage.", "Zwei Mikros. Eine gemeinsame Bühne.", "Dos micros. Un escenario para todos.", "Deux micros. Une scène à partager.", "Due microfoni. Un palco da condividere."],
    ["Sing your hearts out", "Zusammen alles geben", "Cantad con el corazón", "Chantez de tout cœur", "Cantate con il cuore"],
    ["Draw a song", "Song ziehen", "Sortea una canción", "Tire une chanson", "Estrai una canzone"],
    ["Gather your friends", "Freunde einladen", "Reúne a tus amigos", "Rassemble tes amis", "Riunisci gli amici"],
    ["Two microphones. Big moments.", "Zwei Mikros. Große Momente.", "Dos micros. Grandes momentos.", "Deux micros. De grands moments.", "Due microfoni. Grandi momenti."],
    ["Choose a profile or join as a guest.", "Wählt ein Profil oder singt als Gast mit.", "Elegid un perfil o cantad como invitados.", "Choisissez un profil ou chantez en invité.", "Scegliete un profilo o cantate come ospiti."],
    ["Pick your people. Share the spotlight.", "Eure Stimmen. Euer großer Auftritt.", "Vuestras voces. Vuestro gran momento.", "Vos voix. Votre grand moment.", "Le vostre voci. Il vostro momento."],
    ["Who's taking the stage?", "Wer erobert die Bühne?", "¿Quién sube al escenario?", "Qui monte sur scène ?", "Chi sale sul palco?"],
    ["Left/Right: change value · Enter / Esc: done", "←/→: Wert ändern · Enter / Esc: fertig", "←/→: cambiar valor · Intro / Esc: listo", "←/→ : modifier · Entrée / Échap : terminer", "←/→: modifica valore · Invio / Esc: fine"],
    ["Arrows / Tab: choose · Enter: select or edit · Esc: back", "Pfeile / Tab: wählen · Enter: öffnen oder bearbeiten · Esc: zurück", "Flechas / Tab: elegir · Intro: seleccionar o editar · Esc: volver", "Flèches / Tab : choisir · Entrée : ouvrir ou modifier · Échap : retour", "Frecce / Tab: scegli · Invio: apri o modifica · Esc: indietro"],
    ["Guest", "Gast", "Invitado", "Invité", "Ospite"],
    ["All players", "Alle Spieler", "Todos los jugadores", "Tous les joueurs", "Tutti i giocatori"],
    ["Page {n}", "Seite {n}", "Página {n}", "Page {n}", "Pagina {n}"],
    ["New profile", "Neues Profil", "Nuevo perfil", "Nouveau profil", "Nuovo profilo"],
    ["Create profile", "Profil erstellen", "Crear perfil", "Créer le profil", "Crea profilo"],
    ["Enter a name for the new profile.", "Gib einen Namen für das neue Profil ein.", "Introduce un nombre para el nuevo perfil.", "Saisis un nom pour le nouveau profil.", "Inserisci un nome per il nuovo profilo."],
    ["Recently played first · Type to search", "Zuletzt gespielt zuerst · Tippen zum Suchen", "Más recientes primero · Escribe para buscar", "Derniers joueurs en premier · Saisir pour chercher", "Ultimi giocatori in cima · Digita per cercare"],
    ["Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back", "Pfeile / Tab: wählen · Enter: bestätigen · Bild↑/↓: Seite · Esc: zurück", "Flechas / Tab: elegir · Intro: seleccionar · RePág/AvPág: página · Esc: volver", "Flèches / Tab : choisir · Entrée : sélectionner · Page↑/↓ : page · Échap : retour", "Frecce / Tab: scegli · Invio: seleziona · Pag↑/↓: pagina · Esc: indietro"],
    ["Select a player to choose a profile. Unassigned players are guests.", "Wähle einen Spieler und sein Profil. Ohne Profil spielst du als Gast.", "Elige un jugador y su perfil. Sin perfil se juega como invitado.", "Choisis un joueur et son profil. Sans profil, tu joues en invité.", "Scegli un giocatore e il suo profilo. Senza profilo giochi come ospite."],
    ["No matching player profile.", "Kein passendes Spielerprofil.", "No hay perfil coincidente.", "Aucun profil correspondant.", "Nessun profilo corrispondente."],
    ["Stats", "Statistiken", "Estadísticas", "Statistiques", "Statistiche"],
    ["Overview", "Übersicht", "Resumen", "Vue d’ensemble", "Panoramica"],
    ["Songs", "Lieder", "Canciones", "Chansons", "Brani"],
    ["Players", "Spieler", "Jugadores", "Joueurs", "Giocatori"],
    ["Search", "Suche", "Buscar", "Rechercher", "Cerca"],
    ["All", "Alle", "Todos", "Tous", "Tutti"],
    ["Mode", "Modus", "Modo", "Mode", "Modalità"],
    ["Rules", "Regeln", "Reglas", "Règles", "Regole"],
    ["All time", "Gesamter Zeitraum", "Todo el tiempo", "Toute la période", "Sempre"],
    ["Last 30 days", "Letzte 30 Tage", "Últimos 30 días", "30 derniers jours", "Ultimi 30 giorni"],
    ["Last 7 days", "Letzte 7 Tage", "Últimos 7 días", "7 derniers jours", "Ultimi 7 giorni"],
    ["Sort ↑", "Sortierung ↑", "Orden ↑", "Tri ↑", "Ordine ↑"],
    ["Sort ↓", "Sortierung ↓", "Orden ↓", "Tri ↓", "Ordine ↓"],
    ["Tournament history", "Turnierverlauf", "Historial de torneos", "Historique des tournois", "Cronologia tornei"],
    ["Finished only", "Nur abgeschlossen", "Solo terminados", "Terminés uniquement", "Solo completati"],
    ["All tournaments", "Alle Turniere", "Todos los torneos", "Tous les tournois", "Tutti i tornei"],
    ["Song plays", "Lieddurchläufe", "Canciones cantadas", "Chansons chantées", "Brani cantati"],
    ["Performances", "Gesangsergebnisse", "Interpretaciones", "Interprétations", "Esibizioni"],
    ["Finished", "Abgeschlossen", "Terminados", "Terminés", "Completati"],
    ["Performance history", "Ergebnisverlauf", "Historial de resultados", "Historique des résultats", "Cronologia risultati"],
    ["Loading statistics…", "Statistiken werden geladen…", "Cargando estadísticas…", "Chargement des statistiques…", "Caricamento statistiche…"],
    ["Statistics unavailable. Retry saving.", "Statistiken nicht verfügbar. Mit F5 erneut versuchen.", "Estadísticas no disponibles. Reintenta con F5.", "Statistiques indisponibles. Réessaie avec F5.", "Statistiche non disponibili. Riprova con F5."],
    ["Page {page} · {total} results", "Seite {page} · {total} Ergebnisse", "Página {page} · {total} resultados", "Page {page} · {total} résultats", "Pagina {page} · {total} risultati"],
    ["Recording since", "Erfassung seit", "Registro desde", "Enregistrement depuis", "Registrazione dal"],
    ["Retry saving", "Erneut speichern", "Reintentar guardado", "Réessayer l’enregistrement", "Riprova salvataggio"],
    ["Saving statistics…", "Statistiken werden gespeichert…", "Guardando estadísticas…", "Enregistrement des statistiques…", "Salvataggio statistiche…"],
    ["Statistics saved", "Statistiken gespeichert", "Estadísticas guardadas", "Statistiques enregistrées", "Statistiche salvate"],
    ["Results are not saved. Retry or press Q to quit without saving.", "Ergebnisse nicht gespeichert. Erneut versuchen oder mit Q ohne Speichern beenden.", "Resultados sin guardar. Reintenta o pulsa Q para salir sin guardar.", "Résultats non enregistrés. Réessaie ou Q pour quitter sans enregistrer.", "Risultati non salvati. Riprova o premi Q per uscire senza salvare."],
    ["Choose player profile", "Spielerprofil auswählen", "Elegir perfil", "Choisir un profil", "Scegli profilo"],
    ["This player is already in the roster.", "Dieser Spieler ist bereits ausgewählt.", "Este jugador ya está seleccionado.", "Ce joueur est déjà sélectionné.", "Questo giocatore è già selezionato."],
    ["Song", "Lied", "Canción", "Chanson", "Brano"],
    ["Artist", "Interpret", "Artista", "Artiste", "Artista"],
    ["Last played", "Zuletzt gesungen", "Última vez", "Dernière fois", "Ultima volta"],
    ["Best", "Bestwert", "Mejor", "Meilleur", "Migliore"],
    ["Average", "Durchschnitt", "Promedio", "Moyenne", "Media"],
    ["Date", "Datum", "Fecha", "Date", "Data"],
    ["Status", "Status", "Estado", "Statut", "Stato"],
    ["Participations", "Teilnahmen", "Participaciones", "Participations", "Partecipazioni"],
    ["Wins", "Siege", "Victorias", "Victoires", "Vittorie"],
    ["Shared wins", "Geteilte Siege", "Victorias compartidas", "Victoires partagées", "Vittorie condivise"],
    ["Win rate", "Siegquote", "Porcentaje ganado", "Taux de victoire", "Percentuale vittorie"],
    ["mixed", "Gemischt", "Mixta", "Mixte", "Mista"],
    ["sing", "Singen", "Cantar", "Chanter", "Canta"],
    ["challenge", "Challenge", "Challenge", "Challenge", "Challenge"],
    ["completed", "Abgeschlossen", "Completado", "Terminé", "Completato"],
    ["aborted", "Abgebrochen", "Abandonado", "Abandonné", "Abbandonato"],
    ["failed", "Fehlgeschlagen", "Fallido", "Échec", "Fallito"],
    ["interrupted", "Unterbrochen", "Interrumpido", "Interrompu", "Interrotto"],
    ["in_progress", "Läuft", "En curso", "En cours", "In corso"],
    ["Recording paused · F5: retry", "Erfassung pausiert · F5: erneut versuchen", "Registro pausado · F5: reintentar", "Enregistrement suspendu · F5 : réessayer", "Registrazione sospesa · F5: riprova"],
    ["F5: retry saving · F6: continue without recording", "F5: Speichern erneut versuchen · F6: ohne Erfassung fortfahren", "F5: reintentar · F6: continuar sin registrar", "F5 : réessayer · F6 : continuer sans enregistrer", "F5: riprova · F6: continua senza registrare"],
    ["Completed rounds stay in statistics. This tournament cannot be resumed.", "Abgeschlossene Runden bleiben gespeichert. Das Turnier kann nicht fortgesetzt werden.", "Las rondas completadas quedan guardadas. No se puede reanudar este torneo.", "Les manches terminées restent enregistrées. Ce tournoi ne pourra pas reprendre.", "I turni completati restano salvati. Il torneo non può essere ripreso."],
    ["Length: {duration}", "Länge: {duration}", "Duración: {duration}", "Durée : {duration}", "Durata: {duration}"],
    ["Challenge", "Challenge", "Challenge", "Challenge", "Challenge"],
    ["VS", "VS", "VS", "VS", "VS"],
    ["Rounds", "Runden", "Rondas", "Manches", "Turni"],
    ["Win: 2 points · Draw: 1 · Tie-break: score difference", "Sieg: 2 Punkte · Remis: 1 · Bei Gleichstand: Punktedifferenz", "Victoria: 2 puntos · Empate: 1 · Desempate: diferencia", "Victoire : 2 points · Nul : 1 · Départage : différence", "Vittoria: 2 punti · Pareggio: 1 · Spareggio: differenza"],
    ["Round {n} of {total}", "Runde {n} von {total}", "Ronda {n} de {total}", "Manche {n} sur {total}", "Turno {n} di {total}"],
    ["Microphone {n}", "Mikrofon {n}", "Micrófono {n}", "Micro {n}", "Microfono {n}"],
    ["All songs", "Alle Songs", "Todas las canciones", "Toutes les chansons", "Tutte le canzoni"],
    ["Category", "Kategorie", "Categoría", "Catégorie", "Categoria"],
    ["Draw song", "Song ziehen", "Sortear canción", "Tirer une chanson", "Sorteggia canzone"],
    ["Final standings", "Endstand", "Clasificación final", "Classement final", "Classifica finale"],
    ["Standings", "Rangliste", "Clasificación", "Classement", "Classifica"],
    ["Rank", "Platz", "Puesto", "Rang", "Posto"],
    ["Player", "Spieler", "Jugador", "Joueur", "Giocatore"],
    ["Played", "Spiele", "Jugadas", "Jouées", "Partite"],
    ["W / D / L", "S / U / N", "V / E / D", "V / N / D", "V / P / S"],
    ["Difference", "Differenz", "Diferencia", "Différence", "Differenza"],
    ["Points", "Punkte", "Puntos", "Points", "Punti"],
    ["Finish challenge", "Challenge beenden", "Finalizar Challenge", "Terminer le Challenge", "Termina Challenge"],
    ["Next round", "Nächste Runde", "Siguiente ronda", "Manche suivante", "Prossimo turno"],
    ["Enter: continue · Esc: leave challenge", "Enter: weiter · Esc: Challenge verlassen", "Intro: continuar · Esc: salir del Challenge", "Entrée : continuer · Échap : quitter le Challenge", "Invio: continua · Esc: esci dal Challenge"],
    ["No songs available in this category.", "In dieser Kategorie sind keine Songs verfügbar.", "No hay canciones en esta categoría.", "Aucune chanson dans cette catégorie.", "Nessuna canzone in questa categoria."],
    ["Audio unavailable. Retry or use a joker.", "Audio nicht verfügbar. Erneut versuchen oder Joker nutzen.", "Audio no disponible. Reintenta o usa un comodín.", "Audio indisponible. Réessaie ou utilise un joker.", "Audio non disponibile. Riprova o usa un jolly."],
    ["Leave challenge?", "Challenge verlassen?", "¿Salir del Challenge?", "Quitter le Challenge ?", "Uscire dal Challenge?"],

    ["Back", "Zurück", "Atrás", "Retour", "Indietro"],
    ["Quit", "Beenden", "Salir", "Quitter", "Esci"],
    ["Leave", "Verlassen", "Salir", "Quitter", "Esci"],
    ["Cancel", "Abbrechen", "Cancelar", "Annuler", "Annulla"],
    ["Pause", "Pause", "Pausa", "Pause", "Pausa"],
    ["Resume", "Fortsetzen", "Continuar", "Reprendre", "Riprendi"],
    [
        "Difficulty",
        "Schwierigkeit",
        "Dificultad",
        "Difficulté",
        "Difficoltà",
    ],
    [
        "Player count",
        "Spieleranzahl",
        "Jugadores",
        "Joueurs",
        "Giocatori",
    ],
    ["Paused", "Pausiert", "En pausa", "En pause", "In pausa"],
    [
        "Leave this song?",
        "Song verlassen?",
        "¿Dejar esta canción?",
        "Quitter cette chanson ?",
        "Lasciare il brano?",
    ],
    [
        "Uncategorized",
        "Ohne Kategorie",
        "Sin categoría",
        "Sans catégorie",
        "Senza categoria",
    ],
    ["Sing", "Singen", "Cantar", "Chanter", "Canta"],
    [
        "Settings",
        "Einstellungen",
        "Ajustes",
        "Paramètres",
        "Impostazioni",
    ],
    ["Language", "Sprache", "Idioma", "Langue", "Lingua"],
    [
        "Microphones",
        "Mikrofone",
        "Micrófonos",
        "Microphones",
        "Microfoni",
    ],
    ["Theme", "Design", "Tema", "Thème", "Tema"],
    [
        "Background",
        "Hintergrund",
        "Fondo",
        "Arrière-plan",
        "Sfondo",
    ],
    [
        "Collage count",
        "Collage-Anzahl",
        "Vídeos en collage",
        "Vidéos du collage",
        "Video nel collage",
    ],
    [
        "Collage volume",
        "Collage-Lautstärke",
        "Volumen del collage",
        "Volume du collage",
        "Volume del collage",
    ],
    [
        "Collage song length",
        "Collage-Songdauer",
        "Duración por canción",
        "Durée par chanson",
        "Durata per brano",
    ],
    [
        "Video collage",
        "Video-Collage",
        "Collage de vídeos",
        "Collage vidéo",
        "Collage video",
    ],
    [
        "Animation",
        "Animation",
        "Animación",
        "Animation",
        "Animazione",
    ],
    [
        "Tonight, the stage",
        "Die Bühne",
        "Esta noche,",
        "Ce soir, la scène",
        "Stasera il palco",
    ],
    [
        "belongs to you.",
        "gehört heute dir.",
        "el escenario es tuyo.",
        "est à toi.",
        "è tutto tuo.",
    ],
    [
        "MAKE IT YOURS",
        "GANZ NACH DEINEM GESCHMACK",
        "A TU GUSTO",
        "À TON IMAGE",
        "COME PIACE A TE",
    ],
    [
        "Up/Down = choose   Enter = select   Esc = quit",
        "↑/↓ = wählen   Enter = öffnen   Esc = beenden",
        "↑/↓ = elegir   Intro = abrir   Esc = salir",
        "↑/↓ = choisir   Entrée = ouvrir   Échap = quitter",
        "↑/↓ = scegli   Invio = apri   Esc = esci",
    ],
    [
        "Up/Down = choose   Left/Right = change   Enter = select   Esc = back",
        "↑/↓ = wählen   ←/→ = ändern   Enter = öffnen   Esc = zurück",
        "↑/↓ = elegir   ←/→ = cambiar   Intro = abrir   Esc = volver",
        "↑/↓ = choisir   ←/→ = modifier   Entrée = ouvrir   Échap = retour",
        "↑/↓ = scegli   ←/→ = cambia   Invio = apri   Esc = indietro",
    ],
    [
        "Quit Dracanto?",
        "Dracanto beenden?",
        "¿Salir de Dracanto?",
        "Quitter Dracanto ?",
        "Uscire da Dracanto?",
    ],
    [
        "Who is taking the stage?",
        "Wer kommt auf die Bühne?",
        "¿Quién sale al escenario?",
        "Qui monte sur scène ?",
        "Chi sale sul palco?",
    ],
    [
        "Find your next moment",
        "Finde deinen nächsten Song",
        "Encuentra tu canción",
        "Trouve ta chanson",
        "Trova il tuo brano",
    ],
    [
        "Type to search",
        "Tippen zum Suchen",
        "Escribe para buscar",
        "Saisir pour chercher",
        "Scrivi per cercare",
    ],
    [
        "No songs found",
        "Keine Songs gefunden",
        "No hay canciones",
        "Aucune chanson trouvée",
        "Nessun brano trovato",
    ],
    [
        "No matches",
        "Keine Treffer",
        "Sin resultados",
        "Aucun résultat",
        "Nessun risultato",
    ],
    ["browse", "blättern", "explorar", "parcourir", "sfoglia"],
    [
        "category",
        "Kategorie",
        "categoría",
        "catégorie",
        "categoria",
    ],
    [
        "Tab random",
        "Tab Zufall",
        "Tab aleatorio",
        "Tab au hasard",
        "Tab casuale",
    ],
    [
        "Enter play",
        "Enter starten",
        "Intro cantar",
        "Entrée chanter",
        "Invio canta",
    ],
    [
        "Esc back",
        "Esc zurück",
        "Esc volver",
        "Échap retour",
        "Esc indietro",
    ],
    [
        "Mic setup & pitch test",
        "Mikrofone & Stimmtest",
        "Micrófonos y prueba de voz",
        "Micros et test vocal",
        "Microfoni e prova vocale",
    ],
    [
        "1-4 = player   Up/Down = device   Left/Right = channel   Esc = back",
        "1–4 = Spieler   ↑/↓ = Gerät   ←/→ = Kanal   Esc = zurück",
        "1–4 = jugador   ↑/↓ = dispositivo   ←/→ = canal   Esc = volver",
        "1–4 = joueur   ↑/↓ = appareil   ←/→ = canal   Échap = retour",
        "1–4 = giocatore   ↑/↓ = dispositivo   ←/→ = canale   Esc = indietro",
    ],
    [
        "INPUT DEVICES",
        "EINGABEGERÄTE",
        "DISPOSITIVOS DE ENTRADA",
        "PÉRIPHÉRIQUES D’ENTRÉE",
        "DISPOSITIVI DI INGRESSO",
    ],
    [
        "none found",
        "keine gefunden",
        "ninguno encontrado",
        "aucun trouvé",
        "nessuno trovato",
    ],
    [
        "no pitch detected",
        "Keine Tonhöhe erkannt",
        "No se detecta tono",
        "Aucune hauteur détectée",
        "Nessuna altezza rilevata",
    ],
    [
        "RELATIVE (tuning)",
        "RELATIV (Intonation)",
        "RELATIVO (afinación)",
        "RELATIF (justesse)",
        "RELATIVO (intonazione)",
    ],
    [
        "— sing to see tuning —",
        "— Singe, um deine Intonation zu sehen —",
        "— canta para ver la afinación —",
        "— chante pour voir la justesse —",
        "— canta per vedere l’intonazione —",
    ],
    [
        "You made it shine.",
        "Du hast die Bühne gerockt.",
        "Has brillado.",
        "Tu as brillé.",
        "Hai brillato.",
    ],
    [
        "POINTS / 10 000",
        "PUNKTE / 10 000",
        "PUNTOS / 10 000",
        "POINTS / 10 000",
        "PUNTI / 10 000",
    ],
    [
        "Notes hit",
        "Noten getroffen",
        "Notas acertadas",
        "Notes réussies",
        "Note riuscite",
    ],
    [
        "Best streak",
        "Längste Serie",
        "Mejor racha",
        "Meilleure série",
        "Serie migliore",
    ],
    [
        "Perfect note!",
        "Perfekter Ton!",
        "¡Nota perfecta!",
        "Note parfaite !",
        "Nota perfetta!",
    ],
    [
        "Golden moment!",
        "Goldener Moment!",
        "¡Momento dorado!",
        "Moment en or !",
        "Momento d’oro!",
    ],
    ["easy", "Leicht", "Fácil", "Facile", "Facile"],
    ["medium", "Mittel", "Medio", "Moyen", "Medio"],
    ["hard", "Schwer", "Difícil", "Difficile", "Difficile"],
    [
        "Player {n}",
        "Spieler {n}",
        "Jugador {n}",
        "Joueur {n}",
        "Giocatore {n}",
    ],
    [
        "{n} in a row!",
        "{n} in Folge!",
        "¡{n} seguidas!",
        "{n} de suite !",
        "{n} di fila!",
    ],
    [
        "{device} · channel {channel}",
        "{device} · Kanal {channel}",
        "{device} · canal {channel}",
        "{device} · canal {channel}",
        "{device} · canale {channel}",
    ],
    [
        "PLAYER {n} — ABSOLUTE",
        "SPIELER {n} — ABSOLUT",
        "JUGADOR {n} — ABSOLUTO",
        "JOUEUR {n} — ABSOLU",
        "GIOCATORE {n} — ASSOLUTO",
    ],
    [
        "{pitch} semitones   {hz} Hz",
        "{pitch} Halbtöne   {hz} Hz",
        "{pitch} semitonos   {hz} Hz",
        "{pitch} demi-tons   {hz} Hz",
        "{pitch} semitoni   {hz} Hz",
    ],
    [
        "{cents} cents",
        "{cents} Cent",
        "{cents} cents",
        "{cents} cents",
        "{cents} cent",
    ],
    ["Lyrics size", "Liedtextgröße", "Tamaño de la letra", "Taille des paroles", "Dimensione del testo"],
    ["Large", "Groß", "Grande", "Grande", "Grande"],
    ["Sound effects", "Klangeffekte", "Efectos de sonido", "Effets sonores", "Effetti sonori"],
    ["Picture offset", "Bildversatz", "Desfase de imagen", "Décalage de l'image", "Sfasamento immagine"],
    ["Many TVs show the picture later than they play the sound. This shifts notes, lyrics and video so that both match again. Select it for a test with a circle and a click: raise it if the circle flashes too late, lower it if it flashes too early.", "Bei vielen Fernsehern kommt das Bild später als der Ton. Diese Einstellung verschiebt Noten, Liedtext und Video, damit Bild und Ton wieder zusammenpassen. Wähle sie zum Testen aus, dann leuchtet zu jedem Klick ein Kreis auf: Kommt der Kreis zu spät, erhöhe den Wert. Kommt er zu früh, senke ihn.", "En muchas teles, la imagen llega después del sonido. Este ajuste desplaza notas, letra y vídeo para que imagen y sonido vuelvan a coincidir. Selecciónalo para probar con un círculo y un clic: aumenta el valor si el círculo se ilumina demasiado tarde y redúcelo si se ilumina demasiado pronto.", "Sur beaucoup de télés, l’image arrive après le son. Ce réglage décale les notes, les paroles et la vidéo pour que l’image colle à nouveau au son. Sélectionne-le pour faire un test avec un cercle et un clic : augmente la valeur si le cercle s’allume trop tard, baisse-la s’il s’allume trop tôt.", "Su molte TV l’immagine arriva dopo il suono. Questa impostazione sposta note, testo e video per farli coincidere di nuovo con il suono. Selezionala per fare una prova con un cerchio e un clic: aumenta il valore se il cerchio lampeggia troppo tardi, riducilo se lampeggia troppo presto."],
    ["Tab switches between the channel and these settings.", "Tab wechselt zwischen dem Kanal und diesen Einstellungen.", "Tab cambia entre el canal y estos ajustes.", "Tab passe du canal à ces réglages.", "Tab passa tra il canale e queste impostazioni."],
    ["View", "Ansicht", "Vista", "Vue", "Vista"],
    ["Flawless!", "Makellos!", "¡Impecable!", "Sans faute !", "Impeccabile!"],
    ["Almost!", "Fast!", "¡Casi!", "Presque !", "Quasi!"],
    ["Vibrato!", "Vibrato!", "¡Vibrato!", "Vibrato !", "Vibrato!"],
    ["Choose another song", "Nächsten Song wählen", "Elegir otra canción", "Choisir une autre chanson", "Scegli un altro brano"],
    ["Mic delay {old} → {new} ms fits the singing better", "Mikrofonverzögerung {old} → {new} ms passt besser zum Gesang", "Retardo del micro {old} → {new} ms: se ajusta mejor al canto", "Retard du micro {old} → {new} ms : mieux calé sur le chant", "Ritardo microfono {old} → {new} ms: si adatta meglio al canto"],
    ["Favorites", "Favoriten", "Favoritas", "Favoris", "Preferite"],
    ["New", "Neu", "Nuevas", "Nouveautés", "Nuove"],
    ["Never sung", "Nie gesungen", "Nunca cantadas", "Jamais chantées", "Mai cantate"],
    ["Most sung", "Meistgesungen", "Más cantadas", "Les plus chantées", "Le più cantate"],
    ["Title", "Titel", "Título", "Titre", "Titolo"],
    ["Year", "Jahr", "Año", "Année", "Anno"],
    ["Length", "Länge", "Duración", "Durée", "Durata"],
    ["Loading songs…", "Songs werden geladen…", "Cargando canciones…", "Chargement des chansons…", "Caricamento canzoni…"],
    ["Esc clears the search", "Esc löscht die Suche", "Esc borra la búsqueda", "Échap efface la recherche", "Esc cancella la ricerca"],
    ["Add song folders to {path} and restart the game", "Lege Songordner in {path} ab und starte das Spiel neu", "Añade carpetas de canciones a {path} y reinicia el juego", "Ajoute des dossiers de chansons dans {path} et relance le jeu", "Aggiungi cartelle di canzoni in {path} e riavvia il gioco"],
    // The song editor and duets.
    ["Part", "Stimme", "Voz", "Voix", "Voce"],
    ["General", "Allgemein", "General", "Général", "Generale"],
    ["Saving", "Speichern", "Guardar", "Sauvegarde", "Salvataggio"],
    ["Moving around", "Navigation", "Navegación", "Navigation", "Navigazione"],
    ["Listening", "Anhören", "Escuchar", "Écoute", "Ascolto"],
    ["Kinds of notes", "Notentypen", "Tipos de notas", "Types de notes", "Tipi di note"],
    ["Pitch", "Tonhöhe", "Tono", "Hauteur", "Altezza"],
    ["Singing the notes", "Tonhöhen einsingen", "Cantar las notas", "Chanter les notes", "Cantare le note"],
    ["Position and length", "Position und Länge", "Posición y duración", "Position et durée", "Posizione e durata"],
    ["Lyrics and lines", "Text und Zeilen", "Letra y frases", "Paroles et phrases", "Testo e frasi"],
    ["Preview", "Vorschau", "Vista previa", "Extrait", "Anteprima"],
    ["Duet", "Duett", "Dueto", "Duo", "Duetto"],
    ["GAP and VideoGap", "GAP und VideoGap", "GAP y VideoGap", "GAP et VideoGap", "GAP e VideoGap"],
    ["BPM", "BPM", "BPM", "BPM", "BPM"],
    ["Copying lines", "Zeilen kopieren", "Copiar frases", "Copier des phrases", "Copiare le frasi"],
    ["Open or close this help", "Diese Hilfe öffnen oder schließen", "Abrir o cerrar esta ayuda", "Ouvrir ou fermer cette aide", "Apri o chiudi questa guida"],
    ["Leave the editor", "Editor verlassen", "Salir del editor", "Quitter l’éditeur", "Esci dall’editor"],
    ["Undo", "Rückgängig", "Deshacer", "Annuler", "Annulla"],
    ["Redo", "Wiederholen", "Rehacer", "Rétablir", "Ripeti"],
    ["Open the editor from the song list", "Editor aus der Songliste öffnen", "Abrir el editor desde la lista de canciones", "Ouvrir l’éditeur depuis la liste des chansons", "Apri l’editor dall’elenco dei brani"],
    ["Save the song", "Song speichern", "Guardar la canción", "Enregistrer la chanson", "Salva il brano"],
    ["Save the song with #RELATIVE", "Song mit #RELATIVE speichern", "Guardar la canción con #RELATIVE", "Enregistrer la chanson avec #RELATIVE", "Salva il brano con #RELATIVE"],
    ["Load the song from the file again", "Song neu aus der Datei laden", "Volver a cargar la canción desde el archivo", "Recharger la chanson depuis le fichier", "Ricarica il brano dal file"],
    ["Previous line", "Vorherige Zeile", "Frase anterior", "Phrase précédente", "Frase precedente"],
    ["Next line", "Nächste Zeile", "Frase siguiente", "Phrase suivante", "Frase successiva"],
    ["Previous note", "Vorherige Note", "Nota anterior", "Note précédente", "Nota precedente"],
    ["Next note", "Nächste Note", "Nota siguiente", "Note suivante", "Nota successiva"],
    ["Note: song", "Note: Song", "Nota: canción", "Note : chanson", "Nota: brano"],
    ["Note: tone", "Note: Ton", "Nota: sintetizador", "Note : synthé", "Nota: tono"],
    ["Note: song and tone", "Note: Song und Ton", "Nota: canción y sintetizador", "Note : chanson et synthé", "Nota: brano e tono"],
    ["Line: song and clicks", "Zeile: Song und Klicks", "Frase: canción y clics", "Phrase : chanson et clics", "Frase: brano e clic"],
    ["Line: tones and clicks", "Zeile: Töne und Klicks", "Frase: sintetizador y clics", "Phrase : synthé et clics", "Frase: toni e clic"],
    ["Line: song, tones and clicks", "Zeile: Song, Töne und Klicks", "Frase: canción, sintetizador y clics", "Phrase : chanson, synthé et clics", "Frase: brano, toni e clic"],
    ["From this line to the end: song and clicks", "Ab dieser Zeile bis zum Ende: Song und Klicks", "Desde esta frase hasta el final: canción y clics", "De cette phrase à la fin : chanson et clics", "Da questa frase fino alla fine: brano e clic"],
    ["From this line to the end: tones and clicks", "Ab dieser Zeile bis zum Ende: Töne und Klicks", "Desde esta frase hasta el final: sintetizador y clics", "De cette phrase à la fin : synthé et clics", "Da questa frase fino alla fine: toni e clic"],
    ["From this line to the end: song, tones and clicks", "Ab dieser Zeile bis zum Ende: Song, Töne und Klicks", "Desde esta frase hasta el final: canción, sintetizador y clics", "De cette phrase à la fin : chanson, synthé et clics", "Da questa frase fino alla fine: brano, toni e clic"],
    ["From this line to the end: song and video", "Ab dieser Zeile bis zum Ende: Song und Video", "Desde esta frase hasta el final: canción y vídeo", "De cette phrase à la fin : chanson et vidéo", "Da questa frase fino alla fine: brano e video"],
    ["From this line to the end: song, video and clicks", "Ab dieser Zeile bis zum Ende: Song, Video und Klicks", "Desde esta frase hasta el final: canción, vídeo y clics", "De cette phrase à la fin : chanson, vidéo et clics", "Da questa frase fino alla fine: brano, video e clic"],
    ["Song volume {n} %", "Songlautstärke {n} %", "Volumen de la canción {n} %", "Volume de la chanson {n} %", "Volume del brano {n}%"],
    ["Golden note on or off", "Goldene Note setzen oder aufheben", "Activar o desactivar la nota dorada", "Activer ou désactiver la note dorée", "Attiva o disattiva la nota dorata"],
    ["Freestyle note on or off", "Freestyle-Note setzen oder aufheben", "Activar o desactivar la nota freestyle", "Activer ou désactiver la note freestyle", "Attiva o disattiva la nota freestyle"],
    ["Pitch of the note {n}", "Tonhöhe der Note {n}", "Tono de la nota {n}", "Hauteur de la note {n}", "Altezza della nota {n}"],
    ["Pitch of the line {n}", "Tonhöhe der Zeile {n}", "Tono de la frase {n}", "Hauteur de la phrase {n}", "Altezza della frase {n}"],
    ["Pitch of the whole part {n}", "Tonhöhe der ganzen Stimme {n}", "Tono de toda la voz {n}", "Hauteur de toute la voix {n}", "Altezza di tutta la voce {n}"],
    ["Give the note the pitch you sang last", "Note auf die zuletzt gesungene Tonhöhe setzen", "Dar a la nota el último tono que has cantado", "Donner à la note la dernière hauteur que tu as chantée", "Dai alla nota l’ultima altezza che hai cantato"],
    ["Record your voice for this line", "Diese Zeile einsingen", "Grabar tu voz en esta frase", "Enregistrer ta voix sur cette phrase", "Registra la tua voce per questa frase"],
    ["Record your voice from this line to the end", "Ab dieser Zeile bis zum Ende einsingen", "Grabar tu voz desde esta frase hasta el final", "Enregistrer ta voix à partir de cette phrase jusqu’à la fin", "Registra la tua voce da questa frase fino alla fine"],
    ["Delete the line", "Zeile löschen", "Eliminar la frase", "Supprimer la phrase", "Elimina la frase"],
    ["Delete the note", "Note löschen", "Eliminar la nota", "Supprimer la note", "Elimina la nota"],
    ["Split the note", "Note teilen", "Dividir la nota", "Diviser la note", "Dividi la nota"],
    ["Move the note to the left", "Note nach links verschieben", "Mover la nota a la izquierda", "Déplacer la note vers la gauche", "Sposta la nota a sinistra"],
    ["Move the note to the right", "Note nach rechts verschieben", "Mover la nota a la derecha", "Déplacer la note vers la droite", "Sposta la nota a destra"],
    ["Move the start of the note to the left", "Notenanfang nach links verschieben", "Mover el inicio de la nota a la izquierda", "Déplacer le début de la note vers la gauche", "Sposta l’inizio della nota a sinistra"],
    ["Move the start of the note to the right", "Notenanfang nach rechts verschieben", "Mover el inicio de la nota a la derecha", "Déplacer le début de la note vers la droite", "Sposta l’inizio della nota a destra"],
    ["Move the end of the note to the left", "Notenende nach links verschieben", "Mover el final de la nota a la izquierda", "Déplacer la fin de la note vers la gauche", "Sposta la fine della nota a sinistra"],
    ["Move the end of the note to the right", "Notenende nach rechts verschieben", "Mover el final de la nota a la derecha", "Déplacer la fin de la note vers la droite", "Sposta la fine della nota a destra"],
    ["Make the note longer, even while listening", "Note verlängern, auch beim Anhören", "Alargar la nota, incluso mientras escuchas", "Allonger la note, même pendant l’écoute", "Allunga la nota, anche durante l’ascolto"],
    ["Move all notes from here on to the left", "Alle Noten ab hier nach links verschieben", "Mover a la izquierda todas las notas a partir de aquí", "Déplacer vers la gauche toutes les notes à partir d’ici", "Sposta a sinistra tutte le note da qui in poi"],
    ["Move all notes from here on to the right", "Alle Noten ab hier nach rechts verschieben", "Mover a la derecha todas las notas a partir de aquí", "Déplacer vers la droite toutes les notes à partir d’ici", "Sposta a destra tutte le note da qui in poi"],
    ["Type the text of the notes", "Text der Noten eintippen", "Escribir el texto de las notas", "Saisir le texte des notes", "Scrivi il testo delle note"],
    ["Move the text from here on to the next notes of the line", "Text ab hier auf die nächsten Noten der Zeile verschieben", "Desplazar el texto a partir de aquí a las siguientes notas de la frase", "Décaler le texte à partir d’ici sur les notes suivantes de la phrase", "Sposta il testo da qui in poi sulle note successive della frase"],
    ["Recalculate all line breaks", "Alle Zeilenwechsel neu setzen", "Recalcular todos los cambios de frase", "Recalculer tous les sauts de phrase", "Ricalcola tutti i cambi di frase"],
    ["Start every line with a capital letter", "Jede Zeile mit einem Großbuchstaben beginnen", "Empezar todas las frases con mayúscula", "Commencer chaque phrase par une majuscule", "Inizia ogni frase con la maiuscola"],
    ["Remove unnecessary spaces in all lines", "Überflüssige Leerzeichen in allen Zeilen entfernen", "Quitar los espacios sobrantes de todas las frases", "Supprimer les espaces inutiles dans toutes les phrases", "Rimuovi gli spazi superflui da tutte le frasi"],
    ["Start a new line at this note", "Mit dieser Note eine neue Zeile beginnen", "Empezar una frase nueva en esta nota", "Commencer une nouvelle phrase à cette note", "Inizia una nuova frase da questa nota"],
    ["Join the line with the next one", "Zeile mit der nächsten verbinden", "Unir la frase con la siguiente", "Fusionner la phrase avec la suivante", "Unisci la frase alla successiva"],
    ["Set or remove the start of the preview", "Anfang der Vorschau setzen oder entfernen", "Definir o quitar el inicio de la vista previa", "Définir ou retirer le début de l’extrait", "Imposta o rimuovi l’inizio dell’anteprima"],
    ["Go to the start of the preview", "Zum Anfang der Vorschau springen", "Ir al inicio de la vista previa", "Aller au début de l’extrait", "Vai all’inizio dell’anteprima"],
    ["Set or remove the start of the medley", "Anfang des Medleys setzen oder entfernen", "Definir o quitar el inicio del medley", "Définir ou retirer le début du medley", "Imposta o rimuovi l’inizio del medley"],
    ["Set or remove the end of the medley", "Ende des Medleys setzen oder entfernen", "Definir o quitar el final del medley", "Définir ou retirer la fin du medley", "Imposta o rimuovi la fine del medley"],
    ["Go to the start of the medley", "Zum Anfang des Medleys springen", "Ir al inicio del medley", "Aller au début du medley", "Vai all’inizio del medley"],
    ["Go to the end of the medley", "Zum Ende des Medleys springen", "Ir al final del medley", "Aller à la fin du medley", "Vai alla fine del medley"],
    ["Play the medley", "Medley abspielen", "Reproducir el medley", "Écouter le medley", "Riproduci il medley"],
    ["Add or remove the second part", "Zweite Stimme hinzufügen oder entfernen", "Añadir o quitar la segunda voz", "Ajouter ou retirer la deuxième voix", "Aggiungi o rimuovi la seconda voce"],
    ["Go to part {n}", "Zu Stimme {n} wechseln", "Ir a la voz {n}", "Aller à la voix {n}", "Vai alla voce {n}"],
    ["Copy the line to part {n}", "Zeile in Stimme {n} kopieren", "Copiar la frase a la voz {n}", "Copier la phrase vers la voix {n}", "Copia la frase nella voce {n}"],
    ["Move the line to part {n}", "Zeile in Stimme {n} verschieben", "Mover la frase a la voz {n}", "Déplacer la phrase vers la voix {n}", "Sposta la frase nella voce {n}"],
    ["GAP {n}", "GAP {n}", "GAP {n}", "GAP {n}", "GAP {n}"],
    ["VideoGap {n}", "VideoGap {n}", "VideoGap {n}", "VideoGap {n}", "VideoGap {n}"],
    ["BPM {n}", "BPM {n}", "BPM {n}", "BPM {n}", "BPM {n}"],
    ["Type the BPM, the notes keep their time", "BPM eintippen, die Noten behalten ihre Zeit", "Escribir los BPM sin desplazar las notas", "Saisir le BPM sans décaler les notes", "Scrivi i BPM senza spostare le note"],
    ["Double the BPM, the notes keep their time", "BPM verdoppeln, die Noten behalten ihre Zeit", "Duplicar los BPM sin desplazar las notas", "Doubler le BPM sans décaler les notes", "Raddoppia i BPM senza spostare le note"],
    ["Halve the BPM, the notes keep their time", "BPM halbieren, die Noten behalten ihre Zeit", "Reducir los BPM a la mitad sin desplazar las notas", "Diviser le BPM par deux sans décaler les notes", "Dimezza i BPM senza spostare le note"],
    ["Mark the line for pasting", "Zeile zum Einfügen markieren", "Marcar la frase para pegarla", "Marquer la phrase à coller", "Segna la frase da incollare"],
    ["Paste only the text of the marked line", "Nur den Text der markierten Zeile einfügen", "Pegar solo el texto de la frase marcada", "Coller seulement le texte de la phrase marquée", "Incolla solo il testo della frase segnata"],
    ["Paste text and notes of the marked line", "Text und Noten der markierten Zeile einfügen", "Pegar el texto y las notas de la frase marcada", "Coller le texte et les notes de la phrase marquée", "Incolla testo e note della frase segnata"],
    ["Paste only the notes of the marked line", "Nur die Noten der markierten Zeile einfügen", "Pegar solo las notas de la frase marcada", "Coller seulement les notes de la phrase marquée", "Incolla solo le note della frase segnata"],
    ["Paste {n} lines from the marked one on: they replace this line and the next ones", "{n} Zeilen ab der markierten einfügen: Sie ersetzen die Zeilen ab hier", "Pegar {n} frases desde la marcada: sustituyen a la frase actual y a las siguientes", "Coller {n} phrases depuis la phrase marquée : elles remplacent la phrase actuelle et les suivantes", "Incolla {n} frasi a partire da quella segnata: sostituiscono questa e le successive"],
    ["Paste {n} lines from the marked one on: the first replaces this line, the others follow as new ones", "{n} Zeilen ab der markierten einfügen: Die erste ersetzt diese, der Rest kommt neu dahinter", "Pegar {n} frases desde la marcada: la primera sustituye a la frase actual y las demás se insertan detrás", "Coller {n} phrases depuis la phrase marquée : la 1re remplace la phrase actuelle, les autres s’ajoutent après", "Incolla {n} frasi a partire da quella segnata: la prima sostituisce questa, le altre la seguono"],
    ["Saved. Mistakes in the notes: {n}. {first}", "Gespeichert. Fehler in den Noten: {n}. {first}", "Guardado. Errores en las notas: {n}. {first}", "Enregistré. Erreurs dans les notes : {n}. {first}", "Salvato. Errori nelle note: {n}. {first}"],
    ["Saved without the medley. Mistakes in the notes: {n}. {first}", "Ohne das Medley gespeichert. Fehler in den Noten: {n}. {first}", "Guardado sin el medley. Errores en las notas: {n}. {first}", "Enregistré sans le medley. Erreurs dans les notes : {n}. {first}", "Salvato senza il medley. Errori nelle note: {n}. {first}"],
    ["Song volume: {n} %", "Songlautstärke: {n} %", "Volumen de la canción: {n} %", "Volume de la chanson : {n} %", "Volume del brano: {n}%"],
    ["Lines pasted: {n}", "Eingefügte Zeilen: {n}", "Frases pegadas: {n}", "Phrases collées : {n}", "Frasi incollate: {n}"],
    ["Line copied to part {n}", "Zeile in Stimme {n} kopiert", "Frase copiada a la voz {n}", "Phrase copiée vers la voix {n}", "Frase copiata nella voce {n}"],
    ["Line moved to part {n}", "Zeile in Stimme {n} verschoben", "Frase movida a la voz {n}", "Phrase déplacée vers la voix {n}", "Frase spostata nella voce {n}"],
    ["Length of the medley: {seconds} s", "Länge des Medleys: {seconds} s", "Duración del medley: {seconds} s", "Durée du medley : {seconds} s", "Durata del medley: {seconds} s"],
    ["There are unsaved changes from last time. {key} brings them back.", "Vom letzten Mal gibt es ungespeicherte Änderungen. {key} holt sie zurück.", "Hay cambios sin guardar de la última vez. {key} los recupera.", "Il reste des modifications non enregistrées de la dernière fois. {key} les récupère.", "Ci sono modifiche non salvate dell’ultima volta. {key} le recupera."],
    ["This works only from part {n}.", "Das geht nur von Stimme {n} aus.", "Esto solo funciona desde la voz {n}.", "Cela ne marche que depuis la voix {n}.", "Funziona solo dalla voce {n}."],
    ["File saved", "Datei gespeichert", "Archivo guardado", "Fichier enregistré", "File salvato"],
    ["File saved, but without the medley: it does not work with #RELATIVE.", "Datei gespeichert, aber ohne das Medley: Es geht nicht zusammen mit #RELATIVE.", "Archivo guardado, pero sin el medley: no es compatible con #RELATIVE.", "Fichier enregistré, mais sans le medley : il est incompatible avec #RELATIVE.", "File salvato, ma senza il medley: non è compatibile con #RELATIVE."],
    ["Song loaded again", "Song neu geladen", "Canción cargada de nuevo", "Chanson rechargée", "Brano ricaricato"],
    ["These are the unsaved changes from last time.", "Das sind die ungespeicherten Änderungen vom letzten Mal.", "Estos son los cambios sin guardar de la última vez.", "Voici les modifications non enregistrées de la dernière fois.", "Queste sono le modifiche non salvate dell’ultima volta."],
    ["Note deleted", "Note gelöscht", "Nota eliminada", "Note supprimée", "Nota eliminata"],
    ["Line deleted", "Zeile gelöscht", "Frase eliminada", "Phrase supprimée", "Frase eliminata"],
    ["Line breaks recalculated", "Zeilenwechsel neu gesetzt", "Cambios de frase recalculados", "Sauts de phrase recalculés", "Cambi di frase ricalcolati"],
    ["Capital letters set at the start of the lines", "Großbuchstaben am Zeilenanfang gesetzt", "Mayúsculas añadidas al inicio de las frases", "Majuscules ajoutées au début des phrases", "Maiuscole inserite all’inizio delle frasi"],
    ["Unnecessary spaces removed", "Überflüssige Leerzeichen entfernt", "Se quitaron los espacios sobrantes", "Espaces inutiles supprimés", "Spazi superflui rimossi"],
    ["Line marked", "Zeile markiert", "Frase marcada", "Phrase marquée", "Frase segnata"],
    ["Text pasted", "Text eingefügt", "Texto pegado", "Texte collé", "Testo incollato"],
    ["Line pasted", "Zeile eingefügt", "Frase pegada", "Phrase collée", "Frase incollata"],
    ["Notes pasted", "Noten eingefügt", "Notas pegadas", "Notes collées", "Note incollate"],
    ["BPM and note lengths doubled", "BPM und Notenlängen verdoppelt", "Duplicados los BPM y la duración de las notas", "Le BPM et la durée des notes ont doublé", "BPM e durata delle note raddoppiati"],
    ["BPM and note lengths halved", "BPM und Notenlängen halbiert", "Reducidos a la mitad los BPM y la duración de las notas", "Le BPM et la durée des notes ont été divisés par deux", "BPM e durata delle note dimezzati"],
    ["The song is a duet now. Both parts sing the same.", "Der Song ist jetzt ein Duett. Beide Stimmen singen dasselbe.", "Ahora la canción es un dueto. Las dos voces cantan lo mismo.", "La chanson est maintenant un duo. Les deux voix chantent la même chose.", "Ora il brano è un duetto. Le due voci cantano la stessa cosa."],
    ["The song is no longer a duet. Part 1 is left.", "Der Song ist kein Duett mehr. Stimme 1 bleibt übrig.", "La canción ya no es un dueto. Queda la voz 1.", "La chanson n’est plus un duo. Il reste la voix 1.", "Il brano non è più un duetto. Resta la voce 1."],
    ["There is nothing to undo.", "Es gibt nichts rückgängig zu machen.", "No hay nada que deshacer.", "Il n’y a rien à annuler.", "Non c’è nulla da annullare."],
    ["There is nothing to redo.", "Es gibt nichts zu wiederholen.", "No hay nada que rehacer.", "Il n’y a rien à rétablir.", "Non c’è nulla da ripetere."],
    ["The line already starts at this note.", "Die Zeile beginnt schon mit dieser Note.", "La frase ya empieza en esta nota.", "La phrase commence déjà à cette note.", "La frase inizia già da questa nota."],
    ["There is no line after this one.", "Nach dieser Zeile kommt keine mehr.", "No hay ninguna frase después de esta.", "Il n’y a pas de phrase après celle-ci.", "Dopo questa frase non ce ne sono altre."],
    ["The line has no note after this one.", "Nach dieser Note kommt in der Zeile keine mehr.", "En la frase no hay ninguna nota después de esta.", "Dans la phrase, il n’y a pas de note après celle-ci.", "Dopo questa nota non ce ne sono altre nella frase."],
    ["The only note cannot be deleted.", "Die einzige Note lässt sich nicht löschen.", "La única nota no se puede eliminar.", "La seule note ne peut pas être supprimée.", "L’unica nota non può essere eliminata."],
    ["The only line cannot be deleted.", "Die einzige Zeile lässt sich nicht löschen.", "La única frase no se puede eliminar.", "La seule phrase ne peut pas être supprimée.", "L’unica frase non può essere eliminata."],
    ["Mark a line first.", "Markiere zuerst eine Zeile.", "Marca primero una frase.", "Marque d’abord une phrase.", "Prima segna una frase."],
    ["The marked line has more notes than this one.", "Die markierte Zeile hat mehr Noten als diese.", "La frase marcada tiene más notas que esta.", "La phrase marquée a plus de notes que celle-ci.", "La frase segnata ha più note di questa."],
    ["There are not enough lines from here on or from the marked line on.", "Ab hier oder ab der markierten Zeile gibt es zu wenige Zeilen.", "No hay suficientes frases a partir de aquí o de la marcada.", "Il n’y a pas assez de phrases à partir d’ici ou de la phrase marquée.", "Non ci sono abbastanza frasi da qui in poi o da quella segnata in poi."],
    ["A duet cannot have a medley.", "Ein Duett kann kein Medley haben.", "Un dueto no puede tener medley.", "Un duo ne peut pas avoir de medley.", "Un duetto non può avere un medley."],
    ["A song with #RELATIVE cannot have a medley.", "Ein Song mit #RELATIVE kann kein Medley haben.", "Una canción con #RELATIVE no puede tener medley.", "Une chanson avec #RELATIVE ne peut pas avoir de medley.", "Un brano con #RELATIVE non può avere un medley."],
    ["A duet cannot be saved with #RELATIVE.", "Ein Duett lässt sich nicht mit #RELATIVE speichern.", "Un dueto no se puede guardar con #RELATIVE.", "Un duo ne peut pas être enregistré avec #RELATIVE.", "Un duetto non può essere salvato con #RELATIVE."],
    ["The medley has no start yet.", "Das Medley hat noch keinen Anfang.", "Al medley aún le falta el inicio.", "Il manque encore le début du medley.", "Manca ancora l’inizio del medley."],
    ["The medley has no end yet.", "Das Medley hat noch kein Ende.", "Al medley aún le falta el final.", "Il manque encore la fin du medley.", "Manca ancora la fine del medley."],
    ["The medley ends before it starts.", "Das Medley endet, bevor es anfängt.", "El medley termina antes de empezar.", "Le medley se termine avant de commencer.", "Il medley finisce prima di iniziare."],
    ["The start of the preview is not set yet.", "Der Anfang der Vorschau ist noch nicht gesetzt.", "La canción no tiene definido el inicio de la vista previa.", "Le début de l’extrait n’est pas défini.", "Per questo brano l’inizio dell’anteprima non è impostato."],
    ["This works only in a duet.", "Das geht nur in einem Duett.", "Esto solo funciona en un dueto.", "Cela ne marche que dans un duo.", "Funziona solo in un duetto."],
    ["This does not work in a duet.", "Das geht in einem Duett nicht.", "Esto no funciona en un dueto.", "Cela ne marche pas dans un duo.", "In un duetto non funziona."],
    ["The line only partly overlaps a line of the other part.", "Die Zeile überschneidet sich nur teilweise mit einer Zeile der anderen Stimme.", "La frase solo se solapa en parte con una frase de la otra voz.", "La phrase ne chevauche qu’en partie une phrase de l’autre voix.", "La frase si sovrappone solo in parte a una frase dell’altra voce."],
    ["The notes cannot be moved that far.", "So weit lassen sich die Noten nicht verschieben.", "Las notas no se pueden mover tan lejos.", "Les notes ne peuvent pas être déplacées aussi loin.", "Le note non possono essere spostate così lontano."],
    ["This BPM value does not work.", "Dieser BPM-Wert geht nicht.", "Este valor de BPM no es válido.", "Cette valeur de BPM n’est pas valide.", "Questo valore di BPM non va bene."],
    ["The song is still loading.", "Der Song wird noch geladen.", "La canción aún se está cargando.", "La chanson est encore en cours de chargement.", "Il brano è ancora in caricamento."],
    ["The song cannot be played.", "Der Song lässt sich nicht abspielen.", "La canción no se puede reproducir.", "La chanson ne peut pas être lue.", "Il brano non può essere riprodotto."],
    ["The song is over before this note.", "Der Song ist vor dieser Note zu Ende.", "La canción termina antes de esta nota.", "La chanson se termine avant cette note.", "Il brano finisce prima di questa nota."],
    ["The song has no video.", "Der Song hat kein Video.", "La canción no tiene vídeo.", "La chanson n’a pas de vidéo.", "Il brano non ha un video."],
    ["Nothing was sung yet.", "Es wurde noch nichts gesungen.", "Aún no se ha cantado nada.", "Rien n’a encore été chanté.", "Non è stato ancora cantato nulla."],
    ["Line {line}: {problem}", "Zeile {line}: {problem}", "Frase {line}: {problem}", "Phrase {line} : {problem}", "Frase {line}: {problem}"],
    ["Line {line}, note {note}: {problem}", "Zeile {line}, Note {note}: {problem}", "Frase {line}, nota {note}: {problem}", "Phrase {line}, note {note} : {problem}", "Frase {line}, nota {note}: {problem}"],
    ["Part {part}, line {line}: {problem}", "Stimme {part}, Zeile {line}: {problem}", "Voz {part}, frase {line}: {problem}", "Voix {part}, phrase {line} : {problem}", "Voce {part}, frase {line}: {problem}"],
    ["Part {part}, line {line}, note {note}: {problem}", "Stimme {part}, Zeile {line}, Note {note}: {problem}", "Voz {part}, frase {line}, nota {note}: {problem}", "Voix {part}, phrase {line}, note {note} : {problem}", "Voce {part}, frase {line}, nota {note}: {problem}"],
    ["There are no notes.", "Es gibt keine Noten.", "No hay notas.", "Il n’y a pas de notes.", "Non ci sono note."],
    ["The line has no notes.", "Die Zeile hat keine Noten.", "La frase no tiene notas.", "La phrase n’a pas de notes.", "La frase non ha note."],
    ["The line starts before the line before it ends.", "Die Zeile beginnt, bevor die vorige zu Ende ist.", "La frase empieza antes de que termine la anterior.", "La phrase commence avant la fin de la précédente.", "La frase inizia prima che finisca la precedente."],
    ["The note starts too early.", "Die Note beginnt zu früh.", "La nota empieza demasiado pronto.", "La note commence trop tôt.", "La nota inizia troppo presto."],
    ["The length is negative.", "Die Länge ist negativ.", "La duración es negativa.", "La durée est négative.", "La durata è negativa."],
    ["The note has no length.", "Die Note hat keine Länge.", "La nota no tiene duración.", "La note n’a pas de durée.", "La nota non ha durata."],
    ["The note lasts into the next one.", "Die Note reicht in die nächste hinein.", "La nota se solapa con la siguiente.", "La note déborde sur la suivante.", "La nota si sovrappone alla successiva."],
    ["No note starts where the medley starts.", "Wo das Medley anfängt, beginnt keine Note.", "Ninguna nota empieza donde empieza el medley.", "Aucune note ne commence au début du medley.", "Nessuna nota inizia dove inizia il medley."],
    ["No note ends where the medley ends.", "Wo das Medley aufhört, endet keine Note.", "Ninguna nota termina donde termina el medley.", "Aucune note ne se termine à la fin du medley.", "Nessuna nota finisce dove finisce il medley."],
    ["This key always has the same meaning.", "Diese Taste hat immer dieselbe Bedeutung.", "Esta tecla siempre tiene la misma función.", "Cette touche garde toujours la même fonction.", "Questo tasto ha sempre la stessa funzione."],
    ["The song list needs this key.", "Die Songliste braucht diese Taste.", "La lista de canciones necesita esta tecla.", "La liste des chansons a besoin de cette touche.", "Questo tasto serve all’elenco dei brani."],
    ["The editor needs a key to open it.", "Der Editor braucht eine Taste zum Öffnen.", "Hace falta una tecla para abrir el editor.", "Il faut une touche pour ouvrir l’éditeur.", "Serve un tasto per aprire l’editor."],
    ["Part {n}", "Stimme {n}", "Voz {n}", "Voix {n}", "Voce {n}"],
    ["Tab = swap parts", "Tab = Stimmen tauschen", "Tab = intercambiar las voces", "Tab = échanger les voix", "Tab = scambia le voci"],
    ["Tab = change part", "Tab = Stimme wechseln", "Tab = pasar a la otra voz", "Tab = passer à l’autre voix", "Tab = passa all’altra voce"],
    ["1-{n} = change one part", "1–{n} = einzeln wechseln", "1–{n} = cambio individual", "1–{n} = changement individuel", "1–{n} = cambio individuale"],
    ["Space = pause", "Leertaste = Pause", "Espacio = pausa", "Espace = pause", "Spazio = pausa"],
    ["Space = continue", "Leertaste = weiter", "Espacio = continuar", "Espace = reprendre", "Spazio = riprendi"],
    ["Not saved", "Ungespeichert", "Sin guardar", "Non enregistré", "Non salvato"],
    ["Cannot be saved", "Nicht speicherbar", "No se puede guardar", "Non enregistrable", "Non salvabile"],
    ["Start", "Start", "Inicio", "Début", "Inizio"],
    ["Text", "Text", "Texto", "Texte", "Testo"],
    ["Golden note", "Goldene Note", "Nota dorada", "Note dorée", "Nota dorata"],
    ["Freestyle", "Freestyle", "Freestyle", "Freestyle", "Freestyle"],
    ["Rap", "Rap", "Rap", "Rap", "Rap"],
    ["Golden rap", "Goldener Rap", "Rap dorado", "Rap doré", "Rap dorato"],
    ["Preview starts", "Anfang der Vorschau", "Inicio vista previa", "Début de l’extrait", "Inizio anteprima"],
    ["Medley starts", "Anfang des Medleys", "Inicio del medley", "Début du medley", "Inizio medley"],
    ["Medley ends", "Ende des Medleys", "Final del medley", "Fin du medley", "Fine medley"],
    ["Line break", "Zeilenwechsel", "Cambio de frase", "Saut de phrase", "Cambio frase"],
    ["Line {n}/{total}", "Zeile {n}/{total}", "Frase {n}/{total}", "Phrase {n}/{total}", "Frase {n}/{total}"],
    ["Note {n}/{total}", "Note {n}/{total}", "Nota {n}/{total}", "Note {n}/{total}", "Nota {n}/{total}"],
    ["{key} = {does}", "{key} = {does}", "{key} = {does}", "{key} = {does}", "{key} = {does}"],
    ["text", "Text", "texto", "texte", "testo"],
    ["back", "zurück", "volver", "retour", "indietro"],
    ["Type the text   ←/→ = other note   Enter = done", "Text eintippen   ←/→ = andere Note   Enter = fertig", "Escribe el texto   ←/→ = otra nota   Intro = listo", "Saisis le texte   ←/→ = autre note   Entrée = terminer", "Scrivi il testo   ←/→ = altra nota   Invio = fine"],
    ["Type the BPM   Enter = done   Esc = cancel", "BPM eintippen   Enter = fertig   Esc = abbrechen", "Escribe los BPM   Intro = listo   Esc = cancelar", "Saisis le BPM   Entrée = terminer   Échap = annuler", "Scrivi i BPM   Invio = fine   Esc = annulla"],
    ["Ctrl", "Strg", "Ctrl", "Ctrl", "Ctrl"],
    ["Cmd", "Cmd", "Cmd", "Cmd", "Cmd"],
    ["Alt", "Alt", "Alt", "Alt", "Alt"],
    ["Shift", "Umschalt", "Mayús", "Maj", "Maiusc"],
    ["Esc", "Esc", "Esc", "Échap", "Esc"],
    ["Home", "Pos1", "Inicio", "Début", "Home"],
    ["End", "Ende", "Fin", "Fin", "Fine"],
    ["PageUp", "Bild ↑", "RePág", "Page↑", "Pag↑"],
    ["PageDown", "Bild ↓", "AvPág", "Page↓", "Pag↓"],
    ["Insert", "Einfg", "Insert", "Inser", "Ins"],
    ["Delete", "Entf", "Supr", "Suppr", "Canc"],
    ["Backspace", "Rücktaste", "Retroceso", "Retour arr.", "Backspace"],
    ["Enter", "Enter", "Intro", "Entrée", "Invio"],
    ["Space", "Leertaste", "Espacio", "Espace", "Spazio"],
    ["Tab", "Tab", "Tab", "Tab", "Tab"],
    ["The song was not saved.", "Der Song wurde nicht gespeichert.", "No se ha guardado la canción.", "La chanson n’a pas été enregistrée.", "Il brano non è stato salvato."],
    ["Your changed keys could not be read. The usual ones work.", "Deine geänderten Tasten sind nicht lesbar. Es gelten die üblichen.", "No se pudieron leer tus atajos modificados. Se usan los habituales.", "Tes raccourcis modifiés sont illisibles. Les raccourcis habituels s’appliquent.", "Impossibile leggere le tue scorciatoie modificate. Valgono quelle abituali."],
    ["Changes cannot be saved. {reason}", "Änderungen lassen sich nicht speichern. {reason}", "Los cambios no se pueden guardar. {reason}", "Les modifications ne peuvent pas être enregistrées. {reason}", "Le modifiche non possono essere salvate. {reason}"],
    ["Not saved. {reason}", "Nicht gespeichert. {reason}", "No se ha guardado. {reason}", "Non enregistré. {reason}", "Non salvato. {reason}"],
    ["Another program has changed the file.", "Ein anderes Programm hat die Datei geändert.", "Otro programa ha modificado el archivo.", "Un autre programme a modifié le fichier.", "Un altro programma ha modificato il file."],
    ["The file is no longer there.", "Die Datei ist nicht mehr da.", "El archivo ya no existe.", "Le fichier n’existe plus.", "Il file non esiste più."],
    ["The folder of the song is no longer there.", "Der Ordner des Songs ist nicht mehr da.", "La carpeta de la canción ya no existe.", "Le dossier de la chanson n’existe plus.", "La cartella del brano non esiste più."],
    ["The file is write-protected.", "Die Datei ist schreibgeschützt.", "El archivo está protegido contra escritura.", "Le fichier est protégé en écriture.", "Il file è protetto da scrittura."],
    ["The folder of the song is write-protected.", "Der Ordner des Songs ist schreibgeschützt.", "La carpeta de la canción está protegida contra escritura.", "Le dossier de la chanson est protégé en écriture.", "La cartella del brano è protetta da scrittura."],
    ["The disk is full.", "Der Datenträger ist voll.", "El disco está lleno.", "Le disque est plein.", "Il disco è pieno."],
    ["The file name is too long for a backup copy.", "Der Dateiname ist zu lang für eine Sicherungskopie.", "El nombre del archivo es demasiado largo para una copia de seguridad.", "Le nom du fichier est trop long pour une copie de sauvegarde.", "Il nome del file è troppo lungo per una copia di backup."],
    ["There are unsaved changes from last time, but the file has changed since then. {key} brings them back.", "Vom letzten Mal gibt es ungespeicherte Änderungen, aber die Datei hat sich inzwischen geändert. {key} holt sie zurück.", "Hay cambios sin guardar de la última vez, pero el archivo se ha modificado desde entonces. {key} los recupera.", "Il reste des modifications non enregistrées de la dernière fois, mais le fichier a changé depuis. {key} les récupère.", "Ci sono modifiche non salvate dell’ultima volta, ma da allora il file è cambiato. {key} le recupera."],
    ["Saved, but the song list cannot use the song any more: {reason}", "Gespeichert, aber die Songliste kann den Song nicht mehr verwenden: {reason}", "Guardado, pero la lista de canciones ya no puede usar la canción: {reason}", "Enregistré, mais la liste des chansons ne peut plus utiliser cette chanson : {reason}", "Salvato, ma l’elenco dei brani non può più usare il brano: {reason}"],
    ["Your unsaved changes could not be put aside: {reason}", "Deine ungespeicherten Änderungen konnten nicht gesichert werden: {reason}", "No se pudieron poner a salvo tus cambios sin guardar: {reason}", "Impossible de mettre à l’abri tes modifications non enregistrées : {reason}", "Impossibile mettere al sicuro le tue modifiche non salvate: {reason}"],
    ["Leave the editor?", "Editor verlassen?", "¿Salir del editor?", "Quitter l’éditeur ?", "Uscire dall’editor?"],
    ["There are unsaved changes. They are offered again when you open the song the next time.", "Es gibt ungespeicherte Änderungen. Beim nächsten Öffnen des Songs werden sie dir wieder angeboten.", "Hay cambios sin guardar. Podrás recuperarlos la próxima vez que abras la canción.", "Il y a des modifications non enregistrées. Tu pourras les récupérer la prochaine fois que tu ouvriras la chanson.", "Ci sono modifiche non salvate. Potrai recuperarle la prossima volta che apri il brano."],
    ["There are unsaved changes. They will be lost.", "Es gibt ungespeicherte Änderungen. Sie gehen verloren.", "Hay cambios sin guardar. Se perderán.", "Il y a des modifications non enregistrées. Elles seront perdues.", "Ci sono modifiche non salvate. Andranno perse."],
    ["Overwrite the file?", "Datei überschreiben?", "¿Sobrescribir el archivo?", "Écraser le fichier ?", "Sovrascrivere il file?"],
    ["Overwrite", "Überschreiben", "Sobrescribir", "Écraser", "Sovrascrivi"],
    ["Another program has changed the file since you opened it. Its version is kept as a backup.", "Ein anderes Programm hat die Datei geändert, seit du sie geöffnet hast. Seine Fassung bleibt als Sicherungskopie erhalten.", "Otro programa ha modificado el archivo desde que lo abriste. Su versión se conservará como copia de seguridad.", "Un autre programme a modifié le fichier depuis que tu l’as ouvert. Sa version sera conservée comme copie de sauvegarde.", "Un altro programma ha modificato il file dopo che l’hai aperto. La sua versione resterà come copia di backup."],
    ["Another program has changed the file since you opened it. Its version will be lost, because the backup {name} is there already.", "Ein anderes Programm hat die Datei geändert, seit du sie geöffnet hast. Seine Fassung geht verloren, weil es die Sicherungskopie {name} schon gibt.", "Otro programa ha modificado el archivo desde que lo abriste. Su versión se perderá, porque la copia de seguridad {name} ya existe.", "Un autre programme a modifié le fichier depuis que tu l’as ouvert. Sa version sera perdue, car la copie de sauvegarde {name} existe déjà.", "Un altro programma ha modificato il file dopo che l’hai aperto. La sua versione andrà persa, perché la copia di backup {name} esiste già."],
    ["Write the file again?", "Datei neu schreiben?", "¿Crear de nuevo el archivo?", "Recréer le fichier ?", "Ricreare il file?"],
    ["Save", "Speichern", "Guardar", "Enregistrer", "Salva"],
    ["This song cannot be edited", "Dieser Song lässt sich nicht bearbeiten", "Esta canción no se puede editar", "Cette chanson ne peut pas être modifiée", "Questo brano non può essere modificato"],
    ["The file cannot be read: {reason}", "Die Datei lässt sich nicht lesen: {reason}", "El archivo no se puede leer: {reason}", "Le fichier ne peut pas être lu : {reason}", "Impossibile leggere il file: {reason}"],
    ["The file has no notes.", "Die Datei enthält keine Noten.", "El archivo no tiene notas.", "Le fichier ne contient pas de notes.", "Il file non contiene note."],
    ["Line {line} of the file has a beat with a fraction. Only whole beats can be edited.", "Zeile {line} der Datei hat einen Beat mit Nachkommastellen. Bearbeiten lassen sich nur ganze Beats.", "La línea {line} del archivo tiene un beat con decimales. Solo se pueden editar beats enteros.", "La ligne {line} du fichier contient un beat avec des décimales. Seuls les beats entiers peuvent être modifiés.", "La riga {line} del file contiene un beat con decimali. Si possono modificare solo beat interi."],
    ["Line {line} of the file is for a third part.", "Zeile {line} der Datei gehört zu einer dritten Stimme.", "La línea {line} del archivo es para una tercera voz.", "La ligne {line} du fichier est destinée à une troisième voix.", "La riga {line} del file è per una terza voce."],
    ["Line {line} of the file has a number that cannot be read.", "Zeile {line} der Datei hat eine Zahl, die sich nicht lesen lässt.", "La línea {line} del archivo tiene un número que no se puede leer.", "La ligne {line} du fichier contient un nombre illisible.", "La riga {line} del file contiene un numero illeggibile."],
    ["Shared average", "Gemeinsamer Durchschnitt", "Promedio conjunto", "Moyenne commune", "Media comune"],
    ["One record per song, in duets one per part. Who set the bar?", "Ein Rekord pro Song, in Duetten einer pro Stimme. Wer hat ihn aufgestellt?", "Un récord por canción; en los duetos, uno por voz. ¿Quién lo consiguió?", "Un record par chanson, un par voix dans les duos. Qui a placé la barre ?", "Un record per brano, nei duetti uno per voce. Chi lo ha stabilito?"],
    ["Personal bests by part and difficulty. Every voice can shine.", "Persönliche Bestleistungen je Stimme und Schwierigkeit. Jede Stimme zählt.", "Mejores marcas por voz y dificultad. Cada voz puede brillar.", "Records personnels par voix et difficulté. Chaque voix peut briller.", "Record personali per voce e difficoltà. Ogni voce può brillare."],
    ["←/→ = stop", "←/→ = Stopp", "←/→ = parar", "←/→ = arrêter", "←/→ = ferma"],
    ["There is no sound output. Check your loudspeakers or headphones.", "Es gibt keine Tonausgabe. Prüfe deine Lautsprecher oder Kopfhörer.", "No hay salida de sonido. Revisa tus altavoces o auriculares.", "Il n’y a pas de sortie audio. Vérifie tes haut-parleurs ou ton casque.", "Nessuna uscita audio. Controlla gli altoparlanti o le cuffie."],
    ["Commands and keys", "Befehle und Tasten", "Comandos y teclas", "Commandes et touches", "Comandi e tasti"],
    ["Keys that you have not pressed yet are named as on a US keyboard.", "Tasten, die du noch nicht gedrückt hast, heißen hier wie auf einer US-Tastatur.", "Las teclas que aún no has pulsado aparecen aquí como en un teclado estadounidense.", "Les touches que tu n’as pas encore utilisées sont nommées comme sur un clavier américain.", "I tasti che non hai ancora premuto sono indicati come su una tastiera americana."],
    ["No shortcut", "Kein Tastenkürzel", "Sin atajo", "Aucun raccourci", "Nessuna scorciatoia"],
    ["Press the new keys", "Drücke die neuen Tasten", "Pulsa las teclas nuevas", "Appuie sur les nouvelles touches", "Premi i nuovi tasti"],
    ["The new shortcut replaces the old one.", "Das neue Tastenkürzel ersetzt das alte.", "El nuevo atajo sustituye al anterior.", "Le nouveau raccourci remplace l’ancien.", "La nuova scorciatoia sostituisce la precedente."],
    ["The other shortcuts stay.", "Die anderen Tastenkürzel bleiben.", "Los demás atajos se mantienen.", "Les autres raccourcis restent.", "Le altre scorciatoie restano."],
    ["Nothing arrived? The system may use these keys itself. Try others.", "Nichts angekommen? Vielleicht benutzt das System diese Tasten selbst. Nimm andere.", "¿No ocurre nada? Quizá el propio sistema use esas teclas. Prueba con otras.", "Rien ne se passe ? Le système utilise peut-être déjà ces touches. Essaies-en d’autres.", "Non succede nulla? Forse è il sistema a usare questi tasti. Provane altri."],
    ["This key cannot be assigned.", "Diese Taste lässt sich nicht belegen.", "Esta tecla no se puede asignar.", "Cette touche ne peut pas être attribuée.", "Questo tasto non può essere assegnato."],
    ["{key} already has a command: {command}", "{key} ist schon belegt: {command}", "{key} ya está en uso: {command}", "{key} a déjà une fonction : {command}", "{key} è già in uso: {command}"],
    ["New shortcut: {key}.", "Neues Tastenkürzel: {key}.", "Nuevo atajo: {key}.", "Nouveau raccourci : {key}.", "Nuova scorciatoia: {key}."],
    ["Taken from: {command}", "Entfernt bei: {command}", "Quitado de: {command}", "Retiré de : {command}", "Tolta a: {command}"],
    ["Shortcut removed: {key}", "Tastenkürzel entfernt: {key}", "Atajo quitado: {key}", "Raccourci retiré : {key}", "Scorciatoia rimossa: {key}"],
    ["The command has no shortcut.", "Der Befehl hat kein Tastenkürzel.", "El comando no tiene atajo.", "La commande n’a pas de raccourci.", "Il comando non ha una scorciatoia."],
    ["The command has its original shortcut.", "Der Befehl hat wieder sein ursprüngliches Tastenkürzel.", "El comando vuelve a tener su atajo original.", "La commande a retrouvé son raccourci d’origine.", "Il comando ha di nuovo la sua scorciatoia originale."],
    ["All commands have their original shortcuts.", "Alle Befehle haben wieder ihre ursprünglichen Tastenkürzel.", "Todos los comandos vuelven a tener sus atajos originales.", "Toutes les commandes ont retrouvé leurs raccourcis d’origine.", "Tutti i comandi hanno di nuovo le loro scorciatoie originali."],
    ["Give all commands their original shortcuts again?", "Allen Befehlen wieder ihre ursprünglichen Tastenkürzel geben?", "¿Restablecer los atajos originales de todos los comandos?", "Rétablir les raccourcis d’origine de toutes les commandes ?", "Ripristinare le scorciatoie originali di tutti i comandi?"],
    ["The shortcuts could not be saved. {reason}", "Die Tastenkürzel konnten nicht gespeichert werden. {reason}", "No se pudieron guardar los atajos. {reason}", "Les raccourcis n’ont pas pu être enregistrés. {reason}", "Impossibile salvare le scorciatoie. {reason}"],
    ["On your keyboard these keys do something else: {command}", "Auf deiner Tastatur tun diese Tasten etwas anderes: {command}", "En tu teclado, estas teclas hacen otra cosa: {command}", "Sur ton clavier, ces touches font autre chose : {command}", "Sulla tua tastiera questi tasti fanno altro: {command}"],
    ["Your keyboard has no key for {key}.", "Deine Tastatur hat keine Taste für {key}.", "Tu teclado no tiene ninguna tecla para {key}.", "Ton clavier n’a pas de touche pour {key}.", "La tua tastiera non ha un tasto per {key}."],
    ["Original shortcut: {key}", "Ursprüngliches Tastenkürzel: {key}", "Atajo original: {key}", "Raccourci d’origine : {key}", "Scorciatoia originale: {key}"],
    ["Change", "Ändern", "Cambiar", "Modifier", "Cambia"],
    ["Add", "Hinzufügen", "Añadir", "Ajouter", "Aggiungi"],
    ["Remove", "Entfernen", "Quitar", "Retirer", "Rimuovi"],
    ["Reset", "Zurücksetzen", "Restablecer", "Réinitialiser", "Ripristina"],
    ["Reset all", "Alle zurücksetzen", "Restablecer todo", "Tout réinitialiser", "Ripristina tutto"],
    ["Close", "Schließen", "Cerrar", "Fermer", "Chiudi"],
    ["Take over", "Übernehmen", "Reasignar", "Réattribuer", "Riassegna"],
    ["Duets", "Duette", "Duetos", "Duos", "Duetti"],
    ["Your voice is being recorded   ←/→ = stop", "Deine Stimme wird aufgenommen   ←/→ = Stopp", "Grabando tu voz   ←/→ = parar", "Enregistrement de ta voix en cours   ←/→ = arrêter", "Registrazione della tua voce in corso   ←/→ = ferma"],
    ["{key} edit", "{key} bearbeiten", "{key} editar", "{key} modifier", "{key} modifica"],
    ["File saved. As a duet the song no longer appears in Challenge and Medley.", "Datei gespeichert. Als Duett erscheint der Song nicht mehr in Challenge und Medley.", "Archivo guardado. Al ser un dueto, la canción ya no aparece en Challenge ni en Medley.", "Fichier enregistré. Devenue un duo, la chanson n’apparaît plus dans Challenge ni Medley.", "File salvato. Essendo un duetto, il brano non compare più in Challenge e Medley."],
    ["File saved. The song is no longer a duet.", "Datei gespeichert. Der Song ist kein Duett mehr.", "Archivo guardado. La canción ya no es un dueto.", "Fichier enregistré. La chanson n’est plus un duo.", "File salvato. Il brano non è più un duetto."],
    ["Saved. As a duet the song no longer appears in Challenge and Medley. Mistakes in the notes: {n}. {first}", "Gespeichert. Als Duett erscheint der Song nicht mehr in Challenge und Medley. Fehler in den Noten: {n}. {first}", "Guardado. Al ser un dueto, la canción ya no aparece en Challenge ni en Medley. Errores en las notas: {n}. {first}", "Enregistré. Devenue un duo, la chanson n’apparaît plus dans Challenge ni Medley. Erreurs dans les notes : {n}. {first}", "Salvato. Essendo un duetto, il brano non compare più in Challenge e Medley. Errori nelle note: {n}. {first}"],
    ["The folder has more than one duet now. From the next start on, the song list shows only {file} of them.", "Der Ordner enthält jetzt mehrere Duette. Ab dem nächsten Start zeigt die Songliste davon nur noch {file}.", "Ahora la carpeta contiene varios duetos. Cuando reinicies el juego, la lista de canciones solo mostrará uno: {file}.", "Le dossier contient plusieurs duos. Au prochain démarrage, la liste n’en affichera qu’un : {file}.", "Ora la cartella contiene più di un duetto. Dal prossimo avvio l’elenco dei brani ne mostrerà solo uno: {file}."],
    ["The folder has more than one solo song now. From the next start on, the song list shows only {file} of them.", "Der Ordner enthält jetzt mehrere Solosongs. Ab dem nächsten Start zeigt die Songliste davon nur noch {file}.", "Ahora la carpeta contiene varias canciones a una voz. Cuando reinicies el juego, la lista de canciones solo mostrará una: {file}.", "Le dossier contient plusieurs chansons à une voix. Au prochain démarrage, la liste n’en affichera qu’une : {file}.", "Ora la cartella contiene più di un brano a una voce. Dal prossimo avvio l’elenco dei brani ne mostrerà solo uno: {file}."],
    ["The video cannot be played.", "Das Video lässt sich nicht abspielen.", "El vídeo no se puede reproducir.", "La vidéo ne peut pas être lue.", "Il video non può essere riprodotto."],
    ["{part}: {name}", "{part}: {name}", "{part}: {name}", "{part} : {name}", "{part}: {name}"],
    ["Time to the first note", "Zeit bis zur ersten Note", "Tiempo hasta la primera nota", "Temps avant la première note", "Tempo fino alla prima nota"],
    ["Applause between songs", "Applaus zwischen den Songs", "Aplausos entre canciones", "Applaudissements entre les chansons", "Applausi tra i brani"],
    ["On", "An", "Sí", "Oui", "Sì"],
    ["Off", "Aus", "No", "Non", "No"],
    ["Canti", "Canti", "Canti", "Canti", "Canti"],
    ["Everywhere", "Überall", "En todas partes", "Partout", "Ovunque"],
    ["Not while singing", "Nicht beim Singen", "No al cantar", "Pas pendant le chant", "Non mentre si canta"],
    ["Do you really want me to go?", "Soll ich wirklich gehen?", "¿De verdad quieres que me vaya?", "Tu veux vraiment que je parte ?", "Vuoi davvero che me ne vada?"],
    ["Stay!", "Bleib hier!", "¡Quédate!", "Reste !", "Resta!"],
    ["Only while singing", "Nur beim Singen", "Solo al cantar", "Seulement pendant le chant", "Solo mentre si canta"],
    ["Completely", "Ganz weg", "Del todo", "Complètement", "Del tutto"],
    ["The song brings the fire. You bring the voice.", "Das Lied bringt das Feuer. Du die Stimme.", "La canción pone el fuego. Tú, la voz.", "La chanson apporte le feu. Toi, la voix.", "Il brano porta il fuoco. Tu, la voce."],
    ["The microphone is ready. Are you?", "Das Mikrofon ist bereit. Du auch?", "El micrófono está listo. ¿Y tú?", "Le micro est prêt. Et toi ?", "Il microfono è pronto. E tu?"],
    ["Sad", "Traurig", "Triste", "Triste", "Triste"],
];

/// Keys and translations of one language.
type Catalog = &'static [(&'static str, &'static str)];

const ADDITIONAL: &[(Language, Catalog)] = &[
    (Language::ChineseSimplified, &include!("locales/zh-Hans.rs")),
    (Language::Hindi, &include!("locales/hi.rs")),
    (Language::Bengali, &include!("locales/bn.rs")),
    (Language::PortugueseBrazil, &include!("locales/pt-BR.rs")),
    (Language::Indonesian, &include!("locales/id.rs")),
    (Language::Russian, &include!("locales/ru.rs")),
    (Language::Japanese, &include!("locales/ja.rs")),
    (Language::NigerianPidgin, &include!("locales/pcm.rs")),
    (Language::Marathi, &include!("locales/mr.rs")),
    (Language::Vietnamese, &include!("locales/vi.rs")),
    (Language::Telugu, &include!("locales/te.rs")),
    (Language::Swahili, &include!("locales/sw.rs")),
    (Language::Hausa, &include!("locales/ha.rs")),
    (Language::Turkish, &include!("locales/tr.rs")),
    (Language::Tagalog, &include!("locales/tl.rs")),
    (Language::Tamil, &include!("locales/ta.rs")),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
    fn placeholders(s: &str) -> HashMap<&str, usize> {
        let mut counts = HashMap::new();
        let mut chars = s.char_indices();
        while let Some((index, ch)) = chars.next() {
            assert_ne!(ch, '}', "unmatched closing brace in {s:?}");
            if ch != '{' {
                continue;
            }
            let start = index + 1;
            let end = loop {
                let (index, ch) = chars
                    .next()
                    .unwrap_or_else(|| panic!("unclosed placeholder in {s:?}"));
                assert_ne!(ch, '{', "nested placeholder in {s:?}");
                if ch == '}' {
                    break index;
                }
            };
            let name = &s[start..end];
            assert!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'),
                "invalid placeholder in {s:?}"
            );
            *counts.entry(name).or_default() += 1;
        }
        counts
    }
    #[test]
    fn catalogs_have_unique_keys_complete_text_and_matching_arguments() {
        // The columns of `MESSAGES`, then every other language exactly once.
        assert_eq!(
            Language::ALL[..5],
            [
                Language::English,
                Language::German,
                Language::Spanish,
                Language::French,
                Language::Italian
            ]
        );
        let additional: Vec<_> = ADDITIONAL.iter().map(|(language, _)| *language).collect();
        assert_eq!(additional, Language::ALL[5..]);
        for (_, catalog) in ADDITIONAL {
            assert_eq!(catalog.len(), MESSAGES.len());
            let keys: HashSet<_> = catalog.iter().map(|(key, _)| *key).collect();
            assert_eq!(keys.len(), MESSAGES.len());
            assert!(MESSAGES.iter().all(|row| keys.contains(row[0])));
        }
        let mut keys = HashSet::new();
        for row in MESSAGES {
            assert!(keys.insert(row[0]), "duplicate message: {}", row[0]);
            for language in Language::ALL {
                let translated = translate(language, row[0]);
                assert!(!translated.trim().is_empty());
                assert_eq!(placeholders(row[0]), placeholders(translated), "{}", row[0]);
            }
        }
        for language in Language::ALL {
            assert_eq!(
                translate(language, "unregistered message"),
                "unregistered message"
            );
        }
    }
    /// Settings row labels and the Background values are shown together on
    /// one screen; a shared translation (e.g. Motion = Animation) makes two
    /// different settings indistinguishable.
    #[test]
    fn settings_labels_and_background_values_are_distinct_in_every_language() {
        const SETTINGS_TEXT: &[&str] = &[
            "Microphones",
            "Theme",
            "Background",
            "Collage count",
            "Collage volume",
            "Collage song length",
            "Language",
            "Meet Canti",
            "Canti",
            "Motion",
            "Lyrics size",
            "Sound effects",
            "Video collage",
            "Animation",
        ];
        for language in Language::ALL {
            let mut seen = HashMap::new();
            for source in SETTINGS_TEXT {
                let translated = translate(language, source);
                if let Some(previous) = seen.insert(translated, *source) {
                    panic!("{language:?}: {previous:?} and {source:?} both read {translated:?}");
                }
            }
        }
    }
    /// A muted microphone needs another remedy than a broken one, so nobody may
    /// confuse the two notices.
    #[test]
    fn a_muted_and_a_failed_microphone_read_differently_in_every_language() {
        use crate::mic_test::{mic_notice, MUTED_HELP};
        use rsing_platform::mic::MicState;
        assert_eq!(mic_notice(MicState::Works), None);
        let [muted, failed] = [MicState::Muted, MicState::Failed].map(|m| mic_notice(m).unwrap());
        for language in Language::ALL {
            assert_ne!(translate(language, muted), translate(language, failed));
            if language != Language::default() {
                for source in [muted, MUTED_HELP] {
                    assert_ne!(translate(language, source), source, "{language:?}");
                }
            }
        }
    }
    #[test]
    fn all_catalogs_shape_with_embedded_fonts_only() {
        let mut text = rsing_render::TextRenderer::embedded_only();
        for language in Language::ALL {
            set_language(language);
            for value in MESSAGES
                .iter()
                .map(|r| tr(r[0]))
                .chain([language.native_name()])
            {
                for font in [
                    rsing_render::FontSpec::body(24.),
                    rsing_render::FontSpec::heading(36.),
                ] {
                    assert!(
                        text.has_glyphs(value, font),
                        "missing glyph in {language:?}: {value}"
                    );
                }
            }
        }
        set_language(Language::default());
    }

    #[test]
    #[ignore = "100 complete language cycles with GPU readback; synthetic scenes only"]
    fn localization_gpu_language_cycle_soak() {
        use rsing_render::{Color, DrawList, FontSpec, Renderer, Target};
        use std::hash::{Hash, Hasher};
        let started = std::time::Instant::now();
        let gpu = rsing_render::create_gpu().expect("GPU required for localization soak");
        let mut text = rsing_render::TextRenderer::embedded_only();
        eprintln!("embedded font startup: {:?}", started.elapsed());
        let (texture, view) = rsing_render::offscreen_target(&gpu.device, 1280, 720);
        let target = Target {
            view: &view,
            width: 1280,
            height: 720,
        };
        let mut renderer = Renderer::new(gpu);
        let mut hashes = [0; Language::ALL.len()];
        let mut stable_cache = None;
        for cycle in 0..100 {
            for lang in Language::ALL {
                set_language(lang);
                let gpu = renderer.gpu();
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                let mut list = DrawList::new();
                for (row, value) in [
                    lang.native_name(),
                    tr("Settings"),
                    tr("Canti brings the fire. You bring the voice."),
                    tr("No songs found"),
                    tr("Choose player profile"),
                    "Canti · Alex · 0 1 2 5 11 21",
                ]
                .iter()
                .enumerate()
                {
                    text.draw(
                        &gpu.device,
                        &gpu.queue,
                        &mut list,
                        32.,
                        24. + row as f32 * 100.,
                        value,
                        if row < 2 {
                            FontSpec::heading(36.)
                        } else {
                            FontSpec::body(28.)
                        },
                        Color::WHITE,
                        Some(1200.),
                    );
                }
                renderer.render(&mut text.atlas, &target, Some(Color::BLACK), &list);
                let pixels = rsing_render::readback_rgba8(renderer.gpu(), &texture, 1280, 720);
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                pixels.hash(&mut hash);
                if cycle == 0 {
                    hashes[lang as usize] = hash.finish();
                } else {
                    assert_eq!(
                        hashes[lang as usize],
                        hash.finish(),
                        "glyph corruption at cycle {cycle}, {lang:?}"
                    );
                }
            }
            let counts = text.cache_counts();
            if let Some(expected) = stable_cache {
                assert_eq!(counts, expected, "cache growth at cycle {cycle}");
            } else {
                stable_cache = Some(counts);
            }
            if cycle % 10 == 9 {
                eprintln!(
                    "cycle {}: caches {:?}, elapsed {:?}",
                    cycle + 1,
                    counts,
                    started.elapsed()
                );
            }
        }
        set_language(Language::default());
    }

    #[test]
    fn a_space_stands_only_behind_a_narrow_full_stop() {
        assert_eq!(sentences("Saved.", "More."), "Saved. More.");
        assert_eq!(sentences("保存しました。", "次。"), "保存しました。次。");
    }
    #[test]
    fn placeholder_audit_counts_repetitions_and_formatting_preserves_values() {
        assert_ne!(placeholders("{item} then {item}"), placeholders("{item}"));

        set_language(Language::Spanish);
        assert_eq!(
            message(
                "{device} · channel {channel}",
                &[
                    ("device", "{channel} / Alex".into()),
                    ("channel", "3".into())
                ],
            ),
            "{channel} / Alex · canal 3"
        );
        assert_eq!(
            message("{item} + {item}", &[("item", "{literal}".into())]),
            "{literal} + {literal}"
        );
        set_language(Language::default());
    }
    #[test]
    fn live_switch_preserves_actions_names_and_argument_contents() {
        let menu = crate::main_menu();
        for language in Language::ALL {
            set_language(language);
            assert_eq!(tr("Settings"), translate(language, "Settings"));
            assert_eq!(menu.items[0].0, "Sing");
            let players = crate::PlayerSelectState::new(&["Settings".into(), "".into()]);
            assert_eq!(players.result()[0], "Settings");
            assert_eq!(players.result()[1], numbered("Player {n}", 2));
            for source in MESSAGES.iter().map(|row| row[0]).chain([
                "{device} then {channel} then {device}",
                "{channel} then {device} then {channel}",
            ]) {
                let counts = placeholders(tr(source));
                let args: Vec<_> = counts
                    .keys()
                    .map(|name| (*name, format!("⟦{name}: {{channel}} / 音⟧")))
                    .collect();
                let msg = message(source, &args);
                for (name, value) in &args {
                    assert_eq!(
                        msg.matches(value.as_str()).count(),
                        counts[name],
                        "argument {name} in {source} ({language:?})"
                    );
                }
            }
        }
        set_language(Language::default());
    }
}
