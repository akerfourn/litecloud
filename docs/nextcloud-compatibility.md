# Compatibilité Nextcloud

## Périmètre actuel

Le but est d'utiliser les applications Nextcloud pour les opérations courantes
de fichiers. Le web utilise une API native ; les deux adaptateurs appellent le
même service de fichiers et appliquent la même isolation des utilisateurs.

Les contrats sont vérifiés par des scénarios HTTP locaux sans réseau externe.
**Aucune version d'application Nextcloud réelle n'est encore certifiée.** Les
premiers essais doivent couvrir le desktop et le mobile utilisés par la famille.

## Fonctions implémentées

| Surface       | Fonctionnement                                                           |
| ------------- | ------------------------------------------------------------------------ |
| `/status.php` | Découverte, serveur installé et identité LiteCloud                       |
| OCS v1/v2     | Capacités, utilisateur connecté, suppression du jeton courant            |
| Login Flow v2 | Initialisation, connexion navigateur, approbation, polling unique        |
| Basic Auth    | Jeton d'application personnel, révocable ; pas le mot de passe principal |
| WebDAV        | `/remote.php/dav/files/{user}/`, alias `/remote.php/webdav`              |
| Lecture       | `OPTIONS`, `PROPFIND Depth: 0/1`, `GET`, `HEAD`, Range simple et ETag    |
| Écriture      | `PUT`, `MKCOL`, `MOVE`, `COPY`, `DELETE` vers la corbeille               |
| Conditions    | `If-Match`, `If-None-Match`, `Overwrite`, `Destination` même origine     |
| Métadonnées   | Identifiants stables, permissions, dates, type, taille, quota            |
| Gros fichiers | Envois découpés v2, liste/reprise, suppression de fragments, assemblage  |

Les champs de version Nextcloud annoncent un **profil de compatibilité 32.0**,
distinct de la version propre à LiteCloud (`/api/v1/server`). Le produit reste
identifié comme LiteCloud. Les capacités désactivent les fonctions non prises en
charge ; la version de profil ne signifie pas qu'un serveur Nextcloud complet
est reproduit.

L'URL publique doit être une origine HTTPS, sans sous-chemin. Les réponses du
Login Flow et les destinations WebDAV s'y réfèrent sans faire confiance à
l'en-tête Host ou à des en-têtes proxy fournis par le client. Une autorisation
contient un identifiant navigateur dans le fragment de l'URL, retiré par le
frontend après lecture ; il n'est pas envoyé comme paramètre de requête aux
journaux HTTP.

Les fragments sont numérotés, limités à 10000 et triés avant assemblage. Le
serveur ne les expose pas en téléchargement. `OC-Total-Length` est vérifié à
l'assemblage, `X-OC-Mtime` permet de conserver la date du fichier. La taille
maximale du fichier et le quota restent imposés côté serveur, même si le client
annonce une autre taille.

## Limites assumées

- Pas de Login Flow v1, LDAP/OIDC, CalDAV, CardDAV, apps, Talk ou fédération.
- Pas de partage public, miniature serveur, favoris, versions ou corbeille via
  les API Nextcloud correspondantes. La corbeille LiteCloud reste utilisable sur
  le web, y compris pour les suppressions faites en WebDAV.
- `PROPPATCH` renvoie un multistatus de refus : les propriétés sont protégées.
  Les propriétés inconnues dans `PROPFIND` obtiennent leur propre `404`.
- Pas de `LOCK`, `UNLOCK`, `REPORT`, `Depth: infinity` ni Range multipart.
- Limites explicites : 2000 entrées par réponse de dossier, 4 Mio de XML, 32
  niveaux. Un dépassement est refusé ; aucune liste partielle n'est présentée
  comme complète.
- Les transferts découpés utilisent temporairement davantage d'espace et de
  quota. Le moteur ne fournit pas de chiffrement compatible Nextcloud.

## Reprise des données

SQLite utilise le schéma propre à LiteCloud. Le format des fichiers utilisateurs
reste indépendant de la base. Le manifeste natif d'identités permet de
reconstruire des comptes inactifs et `reindex` reconstruit les métadonnées de
fichiers.

**L'import Nextcloud reste à développer.** Le futur outil devra inventorier la
source sans l'altérer, vérifier les correspondances entre comptes et
répertoires, résoudre les collisions et ne pas traiter tous les noms de dossiers
comme des utilisateurs. Une source chiffrée ou externe devra être identifiée
explicitement.

Les dossiers seuls permettent de reprendre le contenu et de l'associer à de
nouveaux comptes. Conserver les anciens accès exige un export complémentaire des
comptes, de leurs empreintes et éventuellement de la configuration nécessaire à
leur vérification. Le format devra être vérifié pour la version source. En cas
d'incompatibilité, de nouveaux accès seront attribués ; aucun mot de passe ne
sera reconstruit en clair. Les sessions et jetons Nextcloud ne sont pas supposés
portables.

## Essai d'ensemble attendu

Ajouter l'URL publique dans le client, se connecter dans le navigateur et
autoriser le nouvel appareil. Vérifier liste, upload simple et découpé,
download, renommage, déplacement, copie, suppression, interruption/reprise et
conflit de modification. Vérifier ensuite qu'une révocation depuis le web
empêche de nouvelles opérations.

L'essai doit d'abord utiliser un compte et un dossier jetables. Ne pas connecter
immédiatement une synchronisation bidirectionnelle à l'unique copie des données
familiales : le client applique aussi les suppressions reçues du serveur.

## Références officielles

- [Opérations WebDAV](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/basic.html)
- [Login Flow v2](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/LoginFlow/index.html#login-flow-v2)
- [Téléversements découpés](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/chunking.html)
- [API OCS](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/OCS/ocs-api-overview.html)
- [Restauration Nextcloud](https://docs.nextcloud.com/server/stable/admin_manual/maintenance/restore.html)
- [Stockage des mots de passe et jetons](https://docs.nextcloud.com/server/stable/admin_manual/installation/harden_server.html#passwords)
