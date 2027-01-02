# Signing setup for the maintainer

The public Windows build runs without signing credentials. Never submit the private edition. The examples here target 0.5.5 and require validation in SignPath after acceptance.

1. Require MFA for both accounts. Install the SignPath GitHub integration only on this repository. Require a trusted GitHub Actions build from this repository's main branch and a human signing approver. Restrict changes to main and the workflow. Review the commit before approving either request.
2. Create two artifact configurations with slugs `programs` and `installer` from the XML files here. Confirm how the service reads the PE version fields before approving. Update both configurations at the service for each new version. Never replace the product or version checks with a wildcard.
3. In repository Actions settings set SIGNPATH_PROJECT, SIGNPATH_ORGANIZATION_ID and SIGNPATH_POLICY variables. Store the project-scoped submitter token in the SIGNPATH_API_TOKEN secret. Do not grant the submitter approval rights. Check the expected certificate name with the Foundation before the first run.
4. Dispatch Windows build on main with signing selected. Review and approve the two program files first, then the NSIS installer. Check the signed outputs, timestamps, installer behavior and taskbar restoration in a clean Windows VM. The NSIS-generated uninstaller is outside the two signing requests.
5. Publish only verified-installer after manual review. Include the checksum, signing policy and privacy links. Update the policy and add the Foundation credit only once approved. Do not replace old unsigned assets under their existing version tags.

See [SignPath GitHub integration](https://docs.signpath.io/trusted-build-systems/github) and [artifact configuration](https://docs.signpath.io/artifact-configuration/reference).
