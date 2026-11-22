# Invitations et récupération de compte

[English](../account-links.md)

À partir de 0.9.0, l'administrateur peut générer un lien à transmettre lui-même,
sans configurer d'envoi d'email. La création et la révocation demandent son code
2FA habituel. La consultation des liens en attente reste en lecture seule.

## Inviter une personne

1. Dans **Administration**, choisir **Inviter une personne**.
2. Indiquer l'identifiant et le quota en Gio, puis confirmer avec un nouveau
   code de l'application d'authentification.
3. Copier le lien affiché et le transmettre à la personne par un canal privé.
4. La personne ouvre le lien et choisit son mot de passe, puis se connecte par
   le formulaire habituel.

Le lien est valable **7 jours**. Le compte n'est créé qu'après validation du mot
de passe ; il est actif, sans privilège d'administration. L'identifiant et le
quota proviennent de l'invitation et ne peuvent pas être remplacés par le
destinataire. Le 2FA peut ensuite être configuré dans **Mon profil**.

Une nouvelle invitation pour le même identifiant remplace la précédente. Un
identifiant déjà utilisé ne peut pas être invité à nouveau.

## Réinitialiser un mot de passe

Dans la liste des utilisateurs, le bouton en forme de cadenas génère un lien
pour le compte choisi. Il est valable **1 heure** et ne change rien tant que la
personne n'a pas choisi et confirmé son nouveau mot de passe. Un compte
désactivé ne peut pas récupérer l'accès par ce mécanisme.

Si le 2FA est activé sur le compte, le formulaire demande aussi un code de
l'application ou un code de secours inutilisé. Le second facteur et le rôle sont
conservés. La réinitialisation déconnecte les sessions web et révoque les accès
d'application et les demandes de connexion en attente. La personne doit ensuite
se connecter normalement, avec son second facteur s'il est activé.

Un nouveau lien de réinitialisation remplace le précédent pour ce compte. Les
fichiers, la corbeille et le quota ne sont pas modifiés.

## Liens en attente et révocation

Depuis 0.10.0, la réinitialisation du mot de passe révoque aussi les
[partages publics](public-shares.md) du compte. Cela retire les accès délégués
qui auraient pu être créés avant la récupération du compte.

La section **Liens d'accès en attente** affiche le destinataire, le type de lien
et son expiration. Elle permet de révoquer un lien après confirmation 2FA. Les
liens utilisés ou expirés ne figurent plus dans cette liste.

Le lien complet est affiché uniquement au moment de sa génération. Si cette
fenêtre a été fermée avant la copie, générer un nouveau lien. Les liens sont
invalidés lorsque les accès de leur destinataire ou de l'admin émetteur sont
révoqués, notamment lors d'un changement de mot de passe ou de rôle. Une
restauration de sauvegarde révoque toutes les invitations et récupérations en
attente, comme les anciennes connexions.

## Secret dans le fragment

La forme du lien est `/access#token=…`. Le fragment après `#` n'est pas envoyé
avec la requête HTTP de navigation et ne se retrouve donc pas dans les URL des
journaux du serveur. Le navigateur l'extrait et le retire de la barre d'adresse,
puis transmet le jeton dans le corps JSON d'une requête POST sur la même
origine. Un lien reçu dans le même onglet remplace correctement le précédent.

Le jeton reste seulement en mémoire dans la page. Recharger celle-ci après
l'effacement du fragment impose de rouvrir le lien original. La simple ouverture
ou l'inspection ne consomme pas le lien : seul l'enregistrement du mot de passe
l'utilise. Une prévisualisation de message ne crée donc pas de compte et ne
change aucun mot de passe.

Les réponses utilisent `Cache-Control: no-store` et
`Referrer-Policy: no-referrer`. SQLite conserve uniquement l'empreinte SHA-256
d'un secret de 256 bits ; aucun jeton lisible n'est enregistré. La consommation
du lien et l'écriture du compte partagent une transaction. Les calculs de mot de
passe respectent le même budget mémoire que les connexions, avec un seul calcul
à la fois. Les points d'entrée publics sont limités en fréquence.

Références :
[fragments URI (MDN)](https://developer.mozilla.org/en-US/docs/Web/URI/Reference/Fragment)
et
[récupération de mot de passe (OWASP)](https://cheatsheetseries.owasp.org/cheatsheets/Forgot_Password_Cheat_Sheet.html).
