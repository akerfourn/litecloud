// Keep diagnostics stable internally and render the chosen language at the output boundary.
pub(super) fn french(message: &str) -> &str {
    match message {
        "route not found" => "Route introuvable.",
        "LITECLOUD_DATA_DIR must not be empty" => "LITECLOUD_DATA_DIR ne doit pas être vide.",
        "LITECLOUD_PUBLIC_URL must be Unicode" => "LITECLOUD_PUBLIC_URL doit être en Unicode.",
        "LITECLOUD_MAX_UPLOAD_BYTES must be a positive integer" => {
            "LITECLOUD_MAX_UPLOAD_BYTES doit être un entier positif."
        }
        "Invalid LITECLOUD_PUBLIC_URL" => "LITECLOUD_PUBLIC_URL est invalide.",
        "LITECLOUD_PUBLIC_URL must be an origin without credentials, path, query or fragment" => {
            "LITECLOUD_PUBLIC_URL doit être une origine sans identifiants, chemin, paramètres ni fragment."
        }
        "HTTPS is required except for development on loopback" => {
            "HTTPS est requis sauf en développement sur loopback."
        }
        "LITECLOUD_LISTEN must contain valid Unicode" => {
            "LITECLOUD_LISTEN doit être en Unicode valide."
        }
        "LITECLOUD_LISTEN must be an IP address and port" => {
            "LITECLOUD_LISTEN doit contenir une adresse IP et un port."
        }
        "LITECLOUD_WEB_DIR must not be empty" => "LITECLOUD_WEB_DIR ne doit pas être vide.",
        "LITECLOUD_WEB_DIR must contain an index.html file" => {
            "LITECLOUD_WEB_DIR doit contenir un fichier index.html."
        }
        _ => message,
    }
}

pub(super) fn english(message: &str) -> &str {
    match message {
        "Identifiant Nextcloud" => "Nextcloud username",
        "Identifiant, quota ou correspondance de comptes invalide ou dupliqué." => {
            "Invalid or duplicate username, quota, or account mapping."
        }
        "Chemin relatif au dossier files" => "Path relative to the files directory",
        "composant de chemin vide" => "empty path component",
        "composant . ou .. interdit" => "dot and dot-dot components are forbidden",
        "Endpoint OCS inconnu." => "Unknown OCS endpoint.",
        "2FA activé" => "2FA enabled",
        "2FA non configuré" => "2FA not configured",
        "2FA réinitialisé ; sessions et appareils révoqués. Le statut admin reste soumis à une nouvelle configuration 2FA." => {
            "2FA reset. Sessions and devices were revoked. Administrators must set up 2FA again."
        }
        "Accès au stockage refusé." => "Storage access denied.",
        "actif" => "active",
        "Antislash non encodé dans une URL WebDAV." => "Encode backslashes in WebDAV URLs.",
        "Arborescence trop grande." => "Directory tree is too large.",
        "Arborescence trop profonde." => "Directory tree is too deep.",
        "Arrêtez LiteCloud avant de sauvegarder ou restaurer ce stockage." => {
            "Stop LiteCloud before backing up or restoring this data directory."
        }
        "Aucun compte exporté ne possède un dossier files local." => {
            "No exported account has a local files directory."
        }
        "Aucune propriété demandée." => "No properties requested.",
        "Authentification requise ou accès invalide." => {
            "Authentication required or credentials invalid."
        }
        "Ce chemin n'est pas un dossier." => "This path is not a directory.",
        "Ce compte existe déjà." => "This account already exists.",
        "Ce dossier contient déjà 2000 éléments." => {
            "This folder already contains 2,000 entries."
        }
        "Ce fichier n'est pas un média pris en charge." => {
            "This file is not a supported media type."
        }
        "Ce lien est invalide, expiré ou déjà utilisé. Demandez un nouveau lien à l’administrateur." => {
            "This link is invalid, expired, or already used. Ask an administrator for a new link."
        }
        "Ce lien n’est plus en attente." => "This link is no longer pending.",
        "Ce nom existe déjà." => "This name already exists.",
        "Ce partage est indisponible ou expiré." => "This share is unavailable or expired.",
        "Ce stockage appartient déjà à un déplacement journalisé. Consultez son journal avant une autre migration." => {
            "This source already belongs to a journaled move. Check its journal before starting another migration."
        }
        "Ce stockage est réservé par une autre migration." => {
            "Another migration has reserved this data directory."
        }
        "Cette API OCS n'est pas encore prise en charge." => "This OCS API is unsupported.",
        "Cette interface est limitée à 1000 comptes." => {
            "This view is limited to 1,000 accounts."
        }
        "Chemin de manifeste invalide." => "Invalid manifest path.",
        "Chemin de sauvegarde invalide." => "Invalid backup path.",
        "Chemin invalide." => "Invalid path.",
        "Chemin non UTF-8." => "Path is not UTF-8.",
        "Chemin requis." => "A path is required.",
        "Chemin vide ou trop long." => "Path is empty or too long.",
        "chemin vide, supérieur à 1024 octets ou à 32 composants" => {
            "empty path, more than 1,024 bytes, or more than 32 components"
        }
        "Chemin WebDAV invalide." => "Invalid WebDAV path.",
        "Choisissez un compte de service non privilégié ; root est nécessaire pour changer de propriétaire." => {
            "Choose an unprivileged service account. Changing ownership requires root."
        }
        "Clé MFA invalide : restaurez la clé de cette instance." => {
            "Invalid MFA key. Restore the key for this instance."
        }
        "Clé MFA manquante : restaurez .mfa-key depuis la sauvegarde de cette instance." => {
            "Missing MFA key. Restore .mfa-key from this instance's backup."
        }
        "Code invalide ou déjà utilisé." => "Invalid or previously used code.",
        "Code invalide. Le 2FA n'est pas encore activé." => "Invalid code. 2FA is still disabled.",
        "Compte activé ; mot de passe conservé." => {
            "Account enabled. Existing password retained."
        }
        "Compte désactivé ; fichiers conservés." => "Account disabled. Files retained.",
        "Compte introuvable ou désactivé." => "Account missing or disabled.",
        "Comptes importés inactifs. Utilisez users password pour attribuer de nouveaux accès." => {
            "Accounts imported as inactive. Use users password to assign credentials."
        }
        "Configuration expirée ou trop de tentatives. Recommencez." => {
            "Setup expired or reached the attempt limit. Start again."
        }
        "Confirmez cette modification avec le code à 6 chiffres de votre application 2FA." => {
            "Confirm this change with a 6-digit code from your authenticator."
        }
        "Connexion en attente ou expirée." => "Sign-in is pending or expired.",
        "Content-Length invalide." => "Invalid Content-Length.",
        "Contenu de sauvegarde invalide." => "Invalid backup contents.",
        "Correspondance ambiguë dans le journal." => "Ambiguous mapping in the journal.",
        "Correspondance de comptes invalide." => "Invalid account mapping.",
        "Date de fichier antérieure à 1970 non prise en charge." => {
            "File dates before 1970 are unsupported."
        }
        "Date de fichier trop éloignée." => "File date is outside the supported range.",
        "Date de modification invalide." => "Invalid modification date.",
        "Date de sauvegarde invalide." => "Invalid backup date.",
        "Date OCS invalide (AAAA-MM-JJ attendu)." => "Invalid OCS date. Expected YYYY-MM-DD.",
        "Demande de connexion expirée ou déjà utilisée." => {
            "The sign-in request has expired or was already used."
        }
        "Demande expirée ou déjà utilisée." => "The request has expired or was already used.",
        "Déplacement arrêté sans écrasement ni copie de secours. Vérifiez les volumes, chemins et permissions, puis reprenez avec le journal." => {
            "The move stopped without overwriting or copying files. Check filesystems, paths, and permissions, then resume from the journal."
        }
        "Déplacement ou copie dans la même arborescence invalide." => {
            "Invalid move or copy within the same directory tree."
        }
        "Déplacement refusé : volume différent, liens physiques ou permissions spéciales." => {
            "Move rejected due to a different filesystem, hard links, or special permissions."
        }
        "Depth 0 ou 1 requis." => "Depth 0 or 1 is required.",
        "Des attributs de sécurité privilégiés sont présents. Le déplacement est réservé aux données utilisateur ordinaires." => {
            "Privileged security attributes were found. The move supports only ordinary user data."
        }
        "Des clés de chiffrement Nextcloud sont présentes. Un export déchiffré est nécessaire." => {
            "Nextcloud encryption keys are present. Use a decrypted export."
        }
        "Destination externe interdite." => "External destinations are forbidden.",
        "Destination invalide." => "Invalid destination.",
        "Destination manquante." => "Missing destination.",
        "Deux transferts sont déjà en cours." => "Two transfers are already in progress.",
        "Document XML invalide." => "Invalid XML document.",
        "Dossier de compte absent" => "Account directory missing",
        "Dossier files absent" => "Missing files directory",
        "Dossier supprimé ou remplacé." => "Folder removed or replaced.",
        "Empreinte de mot de passe invalide ou paramètres non pris en charge." => {
            "Invalid password hash or unsupported parameters."
        }
        "En-tête OCS-APIRequest requis." => "OCS-APIRequest header required.",
        "Entrée de sauvegarde invalide." => "Invalid backup entry.",
        "Export de comptes ambigu ou trop volumineux." => {
            "Account export is ambiguous or too large."
        }
        "Export de comptes invalide ou trop volumineux." => {
            "Account export is invalid or too large."
        }
        "Export de comptes trop volumineux." => "Account export is too large.",
        "Fichier de sauvegarde invalide ou trop volumineux." => {
            "Backup file is invalid or too large."
        }
        "Fichier de sauvegarde trop volumineux." => "Backup file is too large.",
        "Fichier ou dossier introuvable." => "File or folder not found.",
        "Fichier spécial interdit." => "Special files are forbidden.",
        "Fichier temporaire non reconnu." => "Unrecognized temporary file.",
        "Fichier trop volumineux pour l'index." => "File is too large to index.",
        "Fichiers rendus à Nextcloud ; LiteCloud reste bloqué. Réindexez Nextcloud avant de réactiver ses clients." => {
            "Files returned to Nextcloud. LiteCloud remains blocked. Rescan Nextcloud before reconnecting clients."
        }
        "Format non pris en charge." => "Unsupported format.",
        "Fragments manquants ou dupliqués." => "Missing or duplicate chunks.",
        "Identifiant : 1 à 64 caractères minuscules, chiffres, _, . ou -." => {
            "Use 1 to 64 lowercase letters, numbers, underscores, periods, or hyphens for the username."
        }
        "Identifiant d'archive déjà utilisé." => "Archive ID already in use.",
        "Identifiant de corbeille invalide." => "Invalid trash ID.",
        "Identifiant de téléversement invalide." => "Invalid upload ID.",
        "Identité du journal de déplacement invalide." => "Invalid move journal identity.",
        "Identité ou quota invalide." => "Invalid identity or quota.",
        "Identités exportées sans mot de passe ni jeton." => {
            "Account identities exported without passwords or tokens."
        }
        "If-Match invalide." => "Invalid If-Match.",
        "If-None-Match invalide." => "Invalid If-None-Match.",
        "inactif" => "inactive",
        "Indiquez un seul code 2FA." => "Enter one 2FA code.",
        "Inventaire de sauvegarde incohérent." => "Inconsistent backup inventory.",
        "Journal de déplacement invalide." => "Invalid move journal.",
        "Journal de déplacement non fiable." => "Untrusted move journal.",
        "L'administration exige un compte administrateur et une connexion avec 2FA." => {
            "Administration requires an administrator account signed in with 2FA."
        }
        "L'export des empreintes doit être privé (chmod 600)." => {
            "The password hash export must be private (chmod 600)."
        }
        "L'export doit contenir un objet JSON par ligne." => {
            "The export must contain one JSON object per line."
        }
        "L'opération a échoué sur le serveur." => "The server could not complete the operation.",
        "La base sauvegardée est endommagée ou incompatible." => {
            "The backup database is corrupt or incompatible."
        }
        "La clé MFA doit être privée (mode 600), sans lien physique." => {
            "The MFA key must be private (mode 600) and have no hard links."
        }
        "La corbeille contient trop d'entrées." => "The trash contains too many entries.",
        "La corbeille est pleine. Videz-la pour continuer." => {
            "The trash is full. Empty it to continue."
        }
        "La destination a changé." => "The destination changed.",
        "La destination contient la source." => "The destination contains the source.",
        "La destination doit être extérieure au répertoire source." => {
            "The destination must be outside the source directory."
        }
        "La destination doit être un nouveau répertoire." => {
            "The destination must be a new directory."
        }
        "La destination est dans le dossier source." => {
            "The destination is inside the source folder."
        }
        "La destination existe déjà." => "The destination already exists.",
        "La destination se trouve dans la source." => "The destination is inside the source.",
        "La destination se trouve dans le contenu source." => {
            "The destination is inside the source data."
        }
        "La fin du partage doit être postérieure au début." => {
            "The share must end after it starts."
        }
        "La sauvegarde a changé pendant la restauration." => "The backup changed during restore.",
        "La sauvegarde contient des objets manquants ou inattendus." => {
            "The backup contains missing or unexpected objects."
        }
        "La source a changé depuis l'inventaire. Le stockage reste bloqué ; utilisez le journal pour revenir en arrière." => {
            "The source changed after inventory. Storage remains blocked. Use the journal to roll back."
        }
        "La source a changé pendant l'import." => "The source changed during import.",
        "La source a changé pendant la préparation du déplacement." => {
            "The source changed while preparing the move."
        }
        "La source a changé pendant la sauvegarde." => "The source changed during backup.",
        "La source dépasse les limites de fichiers de LiteCloud." => {
            "The source exceeds LiteCloud's file limits."
        }
        "La source est réservée par un autre journal de déplacement." => {
            "Another move journal has reserved the source."
        }
        "La source et la destination sont le même objet." => {
            "The source and destination are the same object."
        }
        "La source ne doit pas être un lien symbolique." => {
            "The source must not be a symbolic link."
        }
        "La source ou la destination a changé d'identité. Ne reprenez pas sur une autre copie." => {
            "The source or destination identity changed. Resume only on the original storage."
        }
        "Le 2FA est déjà activé." => "2FA is already enabled.",
        "Le chemin d'origine existe déjà." => "The original path already exists.",
        "Le contenu de la sauvegarde a été altéré." => "The backup contents were altered.",
        "Le corps doit être un formulaire URL-encodé." => {
            "The request body must be a URL-encoded form."
        }
        "Le déplacement exige ext2/ext3/ext4, XFS, Btrfs ou tmpfs. Les couches overlay et les systèmes réseau sont refusés." => {
            "The move requires ext2/ext3/ext4, XFS, Btrfs, or tmpfs. Overlay and network filesystems are unsupported."
        }
        "Le déplacement journalisé nécessite Linux." => "Journaled moves require Linux.",
        "Le dossier ne contient pas un stockage LiteCloud valide." => {
            "The directory does not contain valid LiteCloud storage."
        }
        "Le dossier source doit contenir .ncdata ou .ocdata." => {
            "The source directory must contain .ncdata or .ocdata."
        }
        "Le fichier a changé. Actualisez avant de réessayer." => {
            "The file changed. Refresh before trying again."
        }
        "Le fichier a changé. Rouvrez le partage." => "The file changed. Reopen the share.",
        "Le fichier existe déjà." => "The file already exists.",
        "Le journal doit être extérieur au stockage LiteCloud." => {
            "The journal must be outside LiteCloud's data directory."
        }
        "Le journal doit être privé et appartenir à l'utilisateur qui exécute la reprise." => {
            "The journal must be private and owned by the user resuming the move."
        }
        "Le manifeste de la sauvegarde a été altéré." => "The backup manifest was altered.",
        "Le mot de passe doit contenir au moins 8 caractères (1024 octets maximum)." => {
            "The password must contain at least 8 characters and at most 1,024 bytes."
        }
        "Le partage public est disponible pour les fichiers uniquement." => {
            "Public sharing is available for files only."
        }
        "Le répertoire de données doit être privé (chmod 700)." => {
            "The data directory must be private (chmod 700)."
        }
        "Le répertoire de données ne doit pas être un lien symbolique." => {
            "The data directory must not be a symbolic link."
        }
        "Le retour Nextcloud a été engagé. Poursuivez avec migration rollback." => {
            "Rollback to Nextcloud has started. Continue with migration rollback."
        }
        "Le serveur HTTP doit écouter sur loopback ; utilisez un reverse proxy HTTPS pour l'accès distant." => {
            "HTTP must listen on loopback. Use an HTTPS reverse proxy for remote access."
        }
        "Le stockage a changé pendant le déplacement." => "Storage changed during the move.",
        "Le verrou source a disparu. Vérifiez le stockage avant toute reprise." => {
            "The source lock disappeared. Check the storage before resuming."
        }
        "Lecture de la requête expirée." => "The request timed out while reading.",
        "Les chemins du compte sont occupés, manquants ou remplacés. Aucun écrasement n'est autorisé." => {
            "Account paths are occupied, missing, or replaced. Existing entries cannot be overwritten."
        }
        "Les liens symboliques ne sont pas pris en charge." => "Symbolic links are unsupported.",
        "Les mots de passe diffèrent." => "Passwords do not match.",
        "Les quotas choisis ne permettent pas de reprendre tous les fichiers." => {
            "The selected quotas are too small to import all files."
        }
        "Les quotas ne permettent pas la reprise de tous les fichiers." => {
            "The quotas are too small to import all files."
        }
        "Les répertoires de données et du frontend doivent être séparés." => {
            "The data and frontend directories must be separate."
        }
        "Lien symbolique interdit dans le stockage." => "Symbolic links are forbidden in storage.",
        "Lien symbolique interdit." => "Symbolic links are forbidden.",
        "Liens et fichiers spéciaux interdits dans la source." => {
            "Links and special files are forbidden in the source."
        }
        "Liens et fichiers spéciaux interdits dans une sauvegarde." => {
            "Links and special files are forbidden in backups."
        }
        "Limite d'appareils atteinte." => "Device limit reached.",
        "Limite de 1 000 liens de partage atteinte." => {
            "The limit of 1,000 share links has been reached."
        }
        "Limite de 100000 objets atteinte." => "The limit of 100,000 objects has been reached.",
        "Limite de 20 appareils atteinte." => "The limit of 20 devices has been reached.",
        "Limite de dossiers atteinte." => "Folder limit reached.",
        "Limite de fichiers atteinte." => "File limit reached.",
        "Manifeste de sauvegarde endommagé." => "The backup manifest is corrupt.",
        "Manifeste invalide." => "Invalid manifest.",
        "Marqueur de migration inattendu." => "Unexpected migration marker.",
        "Marqueur de sauvegarde invalide." => "Invalid backup marker.",
        "Marqueur Nextcloud invalide." => "Invalid Nextcloud marker.",
        "Marqueur temporaire inattendu. Aucun fichier n'a été écrasé." => {
            "Unexpected temporary marker. Existing files were preserved."
        }
        "Métadonnées de téléversement invalides." => "Invalid upload metadata.",
        "Méthode OCS refusée." => "OCS method rejected.",
        "Méthode WebDAV non prise en charge." => "Unsupported WebDAV method.",
        "Migration inachevée : ce stockage ne doit pas être démarré. Recommencez l'import vers un dossier neuf." => {
            "Migration is incomplete. This storage cannot start. Retry the import into a new directory."
        }
        "MKCOL avec contenu interdit." => "MKCOL with content is forbidden.",
        "Mot de passe incorrect." => "Incorrect password.",
        "Mot de passe invalide." => "Invalid password.",
        "Mot de passe remplacé ; sessions et appareils révoqués. Compte activé." => {
            "Password replaced. Sessions and devices were revoked. Account enabled."
        }
        "Mot de passe trop long." => "Password is too long.",
        "nom contenant \\, :, *, ?, \", <, > ou | (portabilité Windows)" => {
            "name contains a Windows-reserved character"
        }
        "nom contenant un caractère de contrôle" => "name contains a control character",
        "Nom d'appareil invalide." => "Invalid device name.",
        "Nom de dossier non UTF-8." => "Folder name is not UTF-8.",
        "Nom de fichier non UTF-8." => "File name is not UTF-8.",
        "Nom de fichier ou chemin invalide." => "Invalid file name or path.",
        "Nom de fragment invalide." => "Invalid chunk name.",
        "Nom non UTF-8 dans la sauvegarde." => "Backup name is not UTF-8.",
        "Nom non UTF-8." => "Name is not UTF-8.",
        "Nom réservé par le système." => "Name reserved by the operating system.",
        "nom réservé sous Windows (CON, AUX, NUL, COM1, etc.)" => {
            "name reserved on Windows (CON, AUX, NUL, COM1, etc.)"
        }
        "nom supérieur à 255 octets" => "name exceeds 255 bytes",
        "nom terminé par un point ou un espace (portabilité Windows)" => {
            "name ends in a period or space (Windows portability)"
        }
        "Numéro de fragment invalide." => "Invalid chunk number.",
        "Objet inattendu dans le répertoire de sauvegarde." => {
            "Unexpected object in the backup directory."
        }
        "Objet inattendu pendant le changement de permissions." => {
            "Unexpected object during permission change."
        }
        "OC-Total-Length invalide." => "Invalid OC-Total-Length.",
        "Opération de téléversement non prise en charge." => "Unsupported upload operation.",
        "Origine de la requête refusée." => "Request origin rejected.",
        "Overwrite invalide." => "Invalid Overwrite.",
        "Paramètre de connexion absent ou ambigu." => "Missing or ambiguous login parameter.",
        "Paramètre OCS répété." => "Duplicate OCS parameter.",
        "Partage introuvable." => "Share not found.",
        "Permissions invalides dans le journal de reprise." => {
            "Invalid permissions in the recovery journal."
        }
        "Plage de téléchargement invalide." => "Invalid download range.",
        "Plusieurs chemins désignent le même objet physique. Aucun déplacement n'a commencé." => {
            "Several paths refer to the same physical object. The move did not start."
        }
        "Propriété XML trop longue." => "XML property is too long.",
        "Quota dépassé." => "Quota exceeded.",
        "Quota invalide." => "Invalid quota.",
        "Quota Nextcloud invalide ou hors des limites LiteCloud." => {
            "Nextcloud quota is invalid or outside LiteCloud's limits."
        }
        "Quota trop grand." => "Quota is too large.",
        "Réessayez dans un instant." => "Try again shortly.",
        "Relancez le déplacement avec root pour conserver les anciens propriétaires." => {
            "Run the move as root to preserve the original owners."
        }
        "Réponse WebDAV trop volumineuse." => "WebDAV response is too large.",
        "Requête interrompue." => "The request was interrupted.",
        "Requête OCS invalide." => "Invalid OCS request.",
        "Requête OCS trop longue ou illisible." => "OCS request is too long or unreadable.",
        "Requête WebDAV XML invalide." => "Invalid WebDAV XML request.",
        "Ressource introuvable." => "Resource not found.",
        "Rôle administrateur modifié ; sessions web révoquées. L'accès admin exige le 2FA." => {
            "Administrator role changed. Web sessions were revoked. Admin access requires 2FA."
        }
        "Rouvrez le lien pour accéder à ce partage." => "Reopen the link to access this share.",
        "Sauvegarde incomplète ou format invalide." => "Incomplete backup or invalid format.",
        "Sélectionnez un fichier." => "Select a file.",
        "Serveur occupé, réessayez." => "Server busy. Try again.",
        "Serveur occupé." => "Server busy.",
        "Seuil d'aperçu automatique invalide." => "Invalid automatic preview threshold.",
        "Seuls les liens publics en lecture seule sont pris en charge." => {
            "Only read-only public links are supported."
        }
        "Source et destination doivent être sur le même système de fichiers. Aucune copie de secours n'est effectuée." => {
            "The source and destination must be on the same filesystem. Moving across filesystems is unsupported."
        }
        "Stockage occupé. Réessayez." => "Storage busy. Try again.",
        "Taille maximale ou quota dépassé." => "File size limit or quota exceeded.",
        "Taille totale des fragments incorrecte." => "Incorrect total chunk size.",
        "Téléversement expiré." => "Upload expired.",
        "Téléversement introuvable." => "Upload not found.",
        "Toutes les sessions et tous les appareils ont été révoqués." => {
            "All sessions and devices were revoked."
        }
        "Transfert incomplet : taille reçue incorrecte." => {
            "Incomplete transfer. The received size is incorrect."
        }
        "Transfert incomplet." => "Incomplete transfer.",
        "Transfert interrompu ou trop lent." => "The transfer was interrupted or too slow.",
        "Trop d'objets dans la sauvegarde." => "Too many objects in the backup.",
        "Trop d'objets pour ce déplacement." => "Too many objects to move.",
        "Trop d'objets pour cette migration." => "Too many objects to migrate.",
        "Trop d'opérations en attente." => "Too many pending operations.",
        "Trop de codes incorrects. Réessayez dans cinq minutes." => {
            "Too many incorrect codes. Try again in five minutes."
        }
        "Trop de connexions en attente." => "Too many pending sign-ins.",
        "Trop de dossiers à la racine Nextcloud." => "Too many folders at the Nextcloud root.",
        "Trop de fichiers dans ce dossier (2000 maximum par réponse)." => {
            "Too many files in this folder (2,000 per response)."
        }
        "Trop de fichiers dans ce dossier." => "Too many files in this folder.",
        "Trop de fichiers dans la copie." => "Too many files in the copy.",
        "Trop de fragments." => "Too many chunks.",
        "Trop de liens en attente. Révoquez les anciens liens." => {
            "Too many pending links. Revoke older links."
        }
        "Trop de listes simultanées." => "Too many concurrent listings.",
        "Trop de partages ouverts. Réessayez plus tard." => {
            "Too many open shares. Try again later."
        }
        "Trop de propriétés demandées." => "Too many properties requested.",
        "Trop de téléchargements publics simultanés." => "Too many concurrent public downloads.",
        "Trop de téléchargements simultanés." => "Too many concurrent downloads.",
        "Trop de téléversements incomplets." => "Too many incomplete uploads.",
        "Trop de tentatives. Réessayez dans une minute." => {
            "Too many attempts. Try again in one minute."
        }
        "Type de fichier interdit." => "File type is forbidden.",
        "Type de fichier non pris en charge." => "Unsupported file type.",
        "Type de partage public requis." => "Public share type required.",
        "Un chemin du déplacement a été remplacé par un objet inattendu." => {
            "A path in the move was replaced by an unexpected object."
        }
        "Un compte sélectionné est absent de l'export des empreintes." => {
            "A selected account is missing from the password hash export."
        }
        "Un dossier de compte doit être un répertoire ordinaire." => {
            "An account folder must be an ordinary directory."
        }
        "Un dossier porte déjà ce nom." => "A folder already uses this name.",
        "Un fichier a disparu depuis la préparation. Le stockage reste bloqué." => {
            "A file disappeared after preparation. Storage remains blocked."
        }
        "Un identifiant Nextcloud est incompatible avec LiteCloud. Utilisez un mapping manuel ; aucun nom n'a été changé." => {
            "A Nextcloud username is incompatible with LiteCloud. Use a manual mapping."
        }
        "Un identifiant source contient plusieurs composants." => {
            "A source account name contains multiple path components."
        }
        "Un objet de la sauvegarde a été altéré." => "A backup object was altered.",
        "Un objet de la sauvegarde est absent du manifeste." => {
            "A backup object is missing from the manifest."
        }
        "Un quota Nextcloud est illimité ou absent. Précisez --fallback-quota-gib pour choisir explicitement un plafond LiteCloud." => {
            "A Nextcloud quota is missing or unlimited. Use --fallback-quota-gib to choose a LiteCloud limit."
        }
        "Un répertoire de sauvegarde ne doit pas être un lien symbolique." => {
            "A backup directory must not be a symbolic link."
        }
        "Une connexion est en cours. Réessayez." => "Sign-in is in progress. Try again.",
        "Une instance utilise déjà ce stockage. Arrêtez-la avant cette commande." => {
            "An instance already uses this data directory. Stop it before running this command."
        }
        "Une réinitialisation ne modifie pas le quota." => "A reset does not change the quota.",
        "utilisateur" => "user",
        "Utilisateur introuvable." => "User not found.",
        "Valeur OCS invalide." => "Invalid OCS value.",
        "Verrou de migration Nextcloud invalide." => "Invalid Nextcloud migration lock.",
        "Verrou de stockage invalide." => "Invalid storage lock.",
        "Version de base SQLite non prise en charge." => "Unsupported SQLite schema version.",
        "Version de journal non prise en charge." => "Unsupported journal version.",
        "Version de sauvegarde non prise en charge." => "Unsupported backup version.",
        "Version du média invalide." => "Invalid media version.",
        "Version ou nombre de comptes non pris en charge." => {
            "Unsupported version or number of accounts."
        }
        "Version ou taille de manifeste non prise en charge." => {
            "Unsupported manifest version or size."
        }
        "Volume du compte trop important." => "Account data is too large.",
        "Volume total trop important." => "Total data is too large.",
        "Vos fichiers, tout simplement." => "Your files, simply stored.",
        _ => message,
    }
}
