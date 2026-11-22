# Administration et double authentification

[English](../administration.md)

Depuis la version 0.6.0, chaque compte peut activer un second facteur TOTP.
L'administration web exige trois conditions vérifiées par le serveur : compte
actif désigné administrateur en CLI, 2FA configuré et session web ayant validé
ce second facteur. Un jeton d'application ne donne jamais accès à cette API.

L'administration comprend la liste des comptes, la modification de leur quota et
les [seuils d'aperçu automatique](previews.md) depuis 0.8.0. À partir de 0.9.0,
elle génère aussi des
[invitations et liens de réinitialisation](account-links.md), à transmettre
manuellement. Les liens de compte sont distincts des
[liens de partage public](public-shares.md).

## Mon profil

À partir de 0.9.0, **Mon profil** regroupe les informations du compte et la
section **Sécurité et accès** : double authentification, appareils connectés et
changement de mot de passe. L'identifiant, le rôle et le quota sont affichés en
lecture seule ; leur gestion reste réservée à l'administrateur.

La page est accessible dans la navigation ou en cliquant sur son compte dans
l'en-tête. L'adresse `/profile` peut être ouverte directement ou rechargée. Son
code et ses styles ne sont chargés qu'à son ouverture. L'administration conserve
son accès distinct et les mêmes exigences de rôle et de 2FA.

## Modifier la langue de l’instance

Dans **Administration**, modifier **Langue par défaut de l’instance**, choisir
l’anglais ou le français, puis confirmer avec un nouveau code 2FA. Une nouvelle
instance utilise l’anglais. Les comptes réglés sur **Défaut instance**
reprennent ce réglage. Une préférence enregistrée sur le compte est prioritaire
et suit la personne d’un navigateur à l’autre.

Avant la connexion, le réglage de l’instance s’applique sauf si une langue a été
choisie sur ce navigateur. Les autres navigateurs ouverts prennent en compte le
nouveau réglage après rechargement.

## Confirmer une modification de l'administration

À partir de 0.9.0, chaque enregistrement d'un quota ou des seuils d'aperçu,
création ou révocation d'un lien d'accès demande un nouveau code à six chiffres
de l'application d'authentification. La session reste ouverte ; le mot de passe
n'est pas redemandé. Consulter les comptes, leurs quotas ou les réglages ne
demande pas de confirmation.

Le champ se trouve dans la modale d'édition. Un code incorrect conserve les
modifications saisies et vide uniquement le champ de confirmation. Chaque code
accepté ne peut servir qu'une fois, y compris s'il a servi à se connecter :
attendre son renouvellement dans l'application avant un nouvel enregistrement.
Les codes de secours restent réservés aux parcours de connexion et de
récupération ; la confirmation d'administration utilise le code TOTP.

L'API exige l'en-tête `X-LiteCloud-Admin-Code` sur chaque écriture admin, en
plus de la session navigateur, du rôle, du 2FA et de la protection d'origine. Le
code n'apparaît pas dans l'URL et ne doit pas être journalisé. Il n'est conservé
ni dans le stockage du navigateur, ni sous forme lisible côté serveur. La
vérification et la modification partagent une transaction SQLite : un échec
d'écriture ne consomme pas le code. Deux requêtes concurrentes ne peuvent pas
utiliser la même confirmation. Toute nouvelle écriture admin doit passer par
`mfa::confirmed_admin_action`.

Les échecs partagent le compteur 2FA du compte : après cinq codes incorrects, la
vérification est bloquée cinq minutes, y compris sur une autre session ou après
redémarrage. Ces règles reprennent le vérificateur TOTP existant et les
principes d'usage unique de la
[RFC 6238](https://www.rfc-editor.org/rfc/rfc6238#section-5.2).

## Mettre à jour une instance existante

La première ouverture avec 0.6.0 migre SQLite au schéma 3. La version 0.7.0
ajoute ensuite le schéma 4 pour le
[cache des tailles de dossiers](folder-sizes.md). Les comptes existants restent
sans rôle administrateur et sans 2FA jusqu'à leur configuration explicite. Les
sessions existantes restent utilisables pour ces comptes.

La version 0.8.0 applique les schémas 5 pour les seuils d'aperçu et 6 pour les
[totaux de stockage persistants](storage-usage.md). Préserver la base et sa clé
MFA avant cette mise à jour, y compris en venant de 0.7.x. Un binaire 0.7.x ne
peut pas ouvrir une base au schéma 6.

La version 0.9.0 ajoute le schéma 7 pour les invitations et réinitialisations.
Conserver une sauvegarde de la base et de la clé MFA avant la mise à jour ; un
binaire 0.8.x ne peut pas ouvrir le schéma 7. Les comptes et les fichiers
existants sont conservés, et aucune inscription publique n'est activée.

La version 0.10.0 ajoute le schéma 8 pour les partages publics. Sauvegarder la
base et `.mfa-key` avant installation : un binaire 0.9.x ne peut pas ouvrir ce
schéma. La clé protège aussi les secrets des liens, même sans compte avec 2FA.

La version 0.12.0 ajoute le schéma 9 pour les réglages de langue de l’instance
et des comptes. Les comptes existants héritent du réglage de l’instance.

Préserver une sauvegarde récente des fichiers. Pour conserver aussi l'ancienne
base avant cette migration, le script suivant sauvegarde **uniquement les
métadonnées et la configuration** dans un nouveau dossier privé sous `/root`. Il
ne recopie pas les fichiers utilisateur. Adapter le chemin source si
`LITECLOUD_DATA_DIR` diffère du chemin du paquet.

```sh
sudo systemctl stop litecloud
sudo python3 - <<'PY'
import os
import pathlib
import shutil
import sqlite3
import tempfile

os.umask(0o077)
source = pathlib.Path('/var/lib/litecloud/data')
database = source / 'litecloud.sqlite3'
if not database.is_file():
    raise SystemExit('Base absente : vérifier le chemin du stockage.')
target = pathlib.Path(tempfile.mkdtemp(prefix='litecloud-pre-update-', dir='/root'))
with sqlite3.connect(database.as_uri() + '?mode=ro', uri=True) as original:
    with sqlite3.connect(target / 'litecloud.sqlite3') as saved:
        original.backup(saved)
        if saved.execute('PRAGMA quick_check').fetchone()[0] != 'ok':
            raise SystemExit('Échec du contrôle de la base sauvegardée.')
key = source / '.mfa-key'
if key.exists():
    shutil.copyfile(key, target / '.mfa-key')
shutil.copyfile('/etc/litecloud/litecloud.env', target / 'litecloud.env')
print('Sauvegarde des métadonnées :', target)
PY
```

En cas d'erreur, résoudre celle-ci avant de poursuivre. Une fois la sauvegarde
réussie, redémarrer le service puis installer le paquet ; l'installateur
redémarre automatiquement un service précédemment actif :

```sh
sudo systemctl start litecloud
sudo apt install ./litecloud_0.12.0-1_amd64.deb
sudo systemctl status litecloud
```

Un ancien binaire 0.5.x ne peut pas ouvrir le schéma 3. Un retour nécessite une
base compatible et des fichiers cohérents avec cette base : la copie des
métadonnées seule ne permet pas d'annuler les modifications de fichiers faites
depuis. Voir aussi le [déploiement du paquet](deployment.md).

## Désigner un administrateur

Utiliser le compte de connexion existant, ici `alice`. Les commandes CLI exigent
l'arrêt du service pour prendre le verrou exclusif du stockage :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users admin alice
sudo systemctl start litecloud
```

Cette commande révoque les sessions web du compte. Se reconnecter, ouvrir **Mon
profil → Sécurité et accès**, puis configurer le second facteur. Le menu
**Administration** apparaît après validation. L'adresse `/admin` peut ensuite
être ouverte directement et rechargée. Son JavaScript et sa feuille de style
sont chargés à la demande, sans requête à l'API d'administration dans l'usage
courant.

Le rôle ne peut être modifié par aucune API web. Pour le retirer :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users admin alice --remove
sudo systemctl start litecloud
```

`sudo litecloud-admin users list`, service arrêté, affiche aussi le rôle et
l'état de configuration du 2FA. Retirer le rôle conserve le second facteur.

## Configurer volontairement le 2FA

1. Dans **Mon profil → Sécurité et accès**, saisir son mot de passe actuel et
   choisir **Configurer le 2FA**.
2. Scanner le QR code avec une application compatible TOTP, ou saisir la clé
   manuelle : 6 chiffres, période de 30 secondes. Le QR code est généré dans le
   navigateur, sans service tiers.
3. Saisir un code fourni par l'application. Le second facteur n'est activé
   qu'après ce contrôle. La configuration expire après 10 minutes ; cinq
   confirmations incorrectes imposent de recommencer avec le mot de passe.
4. Conserver les dix codes de secours dans un gestionnaire de mots de passe ou
   sur papier. Ils ne sont affichés qu'une fois et chacun ne fonctionne qu'une
   fois. Ils remplacent le code TOTP, jamais le mot de passe.

L'activation remplace le cookie courant, déconnecte les autres sessions et
révoque les jetons d'application. Reconnecter ensuite les applications Nextcloud
ou recréer les mots de passe d'application nécessaires. Les autorisations de
nouveaux appareils passent par la connexion web complète, second facteur inclus.

Une connexion web demande désormais le mot de passe puis le code TOTP, avec
l'option d'utiliser un code de secours. La demande expire après cinq minutes. Un
code TOTP déjà accepté ne peut pas être rejoué : attendre le code suivant. Après
cinq codes incorrects, un blocage de cinq minutes s'applique au compte, même en
recommençant la connexion avec le mot de passe. Garder les horloges du serveur
et du téléphone à l'heure ; la tolérance est d'une période de chaque côté. En
production, conserver l'origine HTTPS exacte dans la configuration.

La désactivation depuis **Mon profil → Sécurité et accès** exige le mot de passe
et un code TOTP nouveau ou un code de secours. Elle déconnecte toutes les
sessions et révoque les jetons d'application. Le rôle administrateur reste
enregistré, mais son accès web disparaît jusqu'à une nouvelle activation du 2FA.

## Perte du téléphone et des codes de secours

Un accès système autorisé au serveur permet de réinitialiser le second facteur :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users reset-totp alice
sudo systemctl start litecloud
```

Cette commande supprime le second facteur, les codes de secours et tous les
accès du compte. Le mot de passe et les fichiers sont conservés. Se reconnecter
avec le mot de passe puis configurer un nouvel authentificateur. Un compte
administrateur réinitialisé n'a pas accès à l'administration avant cela. Changer
ou réinitialiser seulement le mot de passe ne supprime pas le 2FA.

## Modifier les quotas

La page **Administration** liste les comptes, leur état actif ou désactivé, leur
rôle, leur protection 2FA et leur occupation de stockage dans une liste
compacte. Chaque ligne affiche une barre d'usage en lecture seule, avec le même
composant que la barre personnelle du panneau latéral. Aucun champ éditable
n'apparaît dans la liste. Le crayon ouvre une modale avec le quota actuel et
l'espace utilisé. Le quota est exprimé en Gio, modifiable compte par compte,
sans redémarrer le serveur. Les fractions sont arrondies à l'octet le plus
proche. L'interface borne les valeurs aux entiers représentables exactement par
JavaScript.

Un quota abaissé sous l'espace utilisé conserve tous les fichiers. Les nouvelles
opérations soumises au quota utilisent la nouvelle limite ; un transfert déjà
engagé peut terminer avec celle qu'il avait obtenue.

Les totaux sont conservés par utilisateur dans SQLite, y compris pour les
comptes désactivés. La liste les reçoit dans la requête des comptes, sans
parcours du disque ni demande supplémentaire par utilisateur. La même barre
distingue fichiers, corbeille et transferts temporaires ; leur somme constitue
l'occupation du quota. Le bouton **Actualiser** relit ces valeurs en cache.

Le calcul reprend le traitement progressif des dossiers en arrière-plan. Une
mesure périmée reste visible avec `≈` jusqu'à publication d'une nouvelle mesure
complète ; une taille inconnue n'est jamais affichée comme zéro. La page relit
uniquement les données SQLite tant qu'une actualisation est attendue, puis
arrête ces demandes. Les demandes sont suspendues lorsque la page est masquée.
Une erreur réseau conserve les barres déjà chargées. Voir le
[fonctionnement des compteurs](storage-usage.md).

## Secrets et sauvegardes

Les secrets TOTP sont chiffrés par XChaCha20-Poly1305 dans SQLite, avec une clé
aléatoire de 32 octets dans `LITECLOUD_DATA_DIR/.mfa-key`. Le fichier doit
rester privé : mode 600 sous Linux, compte système `litecloud`. Les codes de
secours sont stockés seulement sous forme d'empreintes, liées au compte.

Depuis 0.10.0, cette même clé chiffre les jetons des
[partages publics](public-shares.md), dans un contexte cryptographique distinct.
Ne pas la retirer au motif qu'aucun compte n'a activé le 2FA.

**Conserver SQLite et sa clé `.mfa-key` ensemble dans les sauvegardes privées.**
Cette protection ne remplace pas le chiffrement du disque ou des sauvegardes.
Une clé perdue n'est jamais régénérée silencieusement en présence de secrets
chiffrés. Une clé différente ne permet pas de retrouver les secrets existants.
Ne jamais publier son contenu, le QR code ou les codes de secours.

Les [sauvegardes natives](backups.md) incluent la clé. Une restauration vérifie
qu'elle déchiffre les secrets actifs, conserve les rôles et les seconds
facteurs, et révoque les anciens accès et configurations en attente. Un export
d'identités seul ne contient ni ces secrets ni les rôles : une reconstruction
depuis les seuls fichiers ne restaure pas de privilèges administrateur.

Les dépendances ajoutées évitent de réimplémenter les primitives : `totp-rs`
pour TOTP et les URI `otpauth`, RustCrypto `chacha20poly1305` pour le
chiffrement authentifié, `qrcode` pour le dessin local du QR code, chargé
uniquement pendant la configuration. Leurs versions sont verrouillées et les
fonctions de mise à zéro des secrets Rust sont activées.

Références : [TOTP, RFC 6238](https://www.rfc-editor.org/rfc/rfc6238),
[recommandations MFA OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Multifactor_Authentication_Cheat_Sheet.html),
[totp-rs](https://docs.rs/totp-rs/6.0.0/totp_rs/),
[RustCrypto](https://docs.rs/chacha20poly1305/0.11.0/chacha20poly1305/).
