# Invitations et récupération de compte

[English](../account-links.md)

Un administrateur peut inviter une personne ou l’aider à réinitialiser son mot
de passe en lui envoyant un lien privé. LiteCloud peut générer ces liens sans
service d’envoi d’e-mails. La création et la révocation demandent un
[nouveau code de double authentification](administration.md#confirmer-une-modification-de-ladministration).

## Inviter une personne

1. Dans **Administration**, sélectionnez **Inviter une personne**.
2. Saisissez l’identifiant et le quota en Gio, puis confirmez avec un code de
   votre application d’authentification.
3. Copiez le lien affiché et transmettez-le à la personne en privé.
4. La personne ouvre le lien, choisit son mot de passe, puis se connecte.

L’invitation est valable sept jours. Le compte devient actif lorsque la personne
valide son mot de passe. L’identifiant et le quota sont fixés par
l’administrateur. Le compte est créé avec le rôle d’utilisateur. La personne
peut ensuite activer la double authentification dans **Mon profil**.

Une nouvelle invitation remplace le lien en attente pour le même identifiant. Un
compte doit disposer d’un identifiant encore disponible pour être invité.

## Réinitialiser un mot de passe

Dans la liste des comptes, utilisez le bouton en forme de cadenas pour créer un
lien de réinitialisation. Le lien est valable une heure pour un compte actif. Le
mot de passe change lorsque la personne termine le formulaire. Si la double
authentification est activée, le formulaire demande aussi un code
d’authentification ou un code de secours encore inutilisé.

La réinitialisation conserve le rôle et le second facteur, puis déconnecte les
sessions et révoque les mots de passe d’application, les autorisations
d’appareil en attente et les [liens publics](public-shares.md). La personne doit
se reconnecter. Un nouveau lien de réinitialisation remplace le précédent.

## Liens en attente et révocation

**Liens d’accès en attente** indique le destinataire, le type de lien et la date
d’expiration. Pour révoquer un lien, confirmez avec un nouveau code de double
authentification. Les liens expirés ou utilisés disparaissent de la liste.

Le lien complet s’affiche uniquement à sa création. Si vous avez fermé la
fenêtre avant de le copier, créez un nouveau lien. Une révocation des accès du
destinataire ou de l’administrateur qui a créé le lien invalide également ce
dernier. La restauration d’une sauvegarde révoque tous les liens en attente.

## Comment le jeton est protégé

Les liens ont la forme `/access#token=…`. Le navigateur retire le fragment après
l’avoir lu et garde le jeton en mémoire dans la page. Pour continuer après avoir
rechargé la page, ouvrez à nouveau le lien original. Ouvrir un autre lien dans
le même onglet remplace le jeton précédent.

La requête de navigation omet le fragment. Le navigateur envoie le jeton dans le
corps d’une requête POST sur la même origine. Le lien est utilisé lorsque le mot
de passe est enregistré. Une messagerie peut donc en afficher un aperçu sans
créer de compte ni changer de mot de passe.

Les réponses portent les en-têtes `Cache-Control: no-store` et
`Referrer-Policy: no-referrer`. SQLite ne conserve que l’empreinte SHA-256 du
secret de 256 bits. L’utilisation du lien et la modification du compte
s’effectuent dans une même transaction. Les points d’entrée publics ont une
limite de fréquence. Les vérifications et calculs de mots de passe partagent la
même limite qu’à la connexion, avec un calcul à la fois.
