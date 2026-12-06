-- Explicit tenant-scoped policy model. No routes, inherited grants or service credentials.
CREATE TABLE policy_tenants (
    tenant_id UUID PRIMARY KEY CHECK (tenant_id <> '00000000-0000-0000-0000-000000000000'),
    name TEXT NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 128),
    created_by UUID NOT NULL REFERENCES identity_users(user_id)
);
CREATE TABLE policy_memberships (
    tenant_id UUID NOT NULL REFERENCES policy_tenants(tenant_id),
    user_id UUID NOT NULL REFERENCES identity_users(user_id),
    active BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (tenant_id, user_id)
);
CREATE TABLE policy_principals (
    tenant_id UUID NOT NULL REFERENCES policy_tenants(tenant_id),
    principal_id UUID NOT NULL CHECK (principal_id <> '00000000-0000-0000-0000-000000000000'),
    kind TEXT NOT NULL CHECK (kind IN ('human', 'service')),
    user_id UUID,
    sponsor_user_id UUID,
    active BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (tenant_id, principal_id),
    UNIQUE (tenant_id, user_id),
    FOREIGN KEY (tenant_id, user_id) REFERENCES policy_memberships(tenant_id, user_id),
    FOREIGN KEY (tenant_id, sponsor_user_id) REFERENCES policy_memberships(tenant_id, user_id),
    CHECK ((kind = 'human' AND user_id IS NOT NULL AND sponsor_user_id IS NULL)
        OR (kind = 'service' AND user_id IS NULL AND sponsor_user_id IS NOT NULL AND NOT active))
);
CREATE TABLE policy_workspaces (
    tenant_id UUID NOT NULL REFERENCES policy_tenants(tenant_id),
    workspace_id UUID NOT NULL CHECK (workspace_id <> '00000000-0000-0000-0000-000000000000'),
    root_resource_id UUID NOT NULL,
    owner_principal_id UUID NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id),
    FOREIGN KEY (tenant_id, owner_principal_id) REFERENCES policy_principals(tenant_id, principal_id)
);
CREATE TABLE policy_resources (
    tenant_id UUID NOT NULL,
    workspace_id UUID NOT NULL,
    resource_id UUID NOT NULL UNIQUE CHECK (resource_id <> '00000000-0000-0000-0000-000000000000'),
    parent_resource_id UUID,
    kind TEXT NOT NULL CHECK (kind IN ('file', 'folder')),
    name TEXT COLLATE "C" NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 255),
    owner_principal_id UUID NOT NULL,
    deleted BOOLEAN NOT NULL DEFAULT FALSE,
    blocked BOOLEAN NOT NULL DEFAULT FALSE,
    policy_version SMALLINT NOT NULL DEFAULT 1 CHECK (policy_version = 1),
    policy_epoch BIGINT NOT NULL DEFAULT 1 CHECK (policy_epoch > 0),
    PRIMARY KEY (tenant_id, workspace_id, resource_id),
    UNIQUE (tenant_id, workspace_id, parent_resource_id, name),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES policy_workspaces(tenant_id, workspace_id),
    FOREIGN KEY (tenant_id, workspace_id, parent_resource_id)
        REFERENCES policy_resources(tenant_id, workspace_id, resource_id),
    FOREIGN KEY (tenant_id, owner_principal_id) REFERENCES policy_principals(tenant_id, principal_id)
);
ALTER TABLE policy_workspaces ADD CONSTRAINT policy_workspace_root
    FOREIGN KEY (tenant_id, workspace_id, root_resource_id)
    REFERENCES policy_resources(tenant_id, workspace_id, resource_id) DEFERRABLE INITIALLY DEFERRED;

-- Edges/kinds/ownership are immutable in this baseline. Insertion references only
-- existing parents, so a cycle cannot form, even under concurrent insertion.
-- Enabling moves requires a reviewed serialized implementation in a later slice.
CREATE FUNCTION policy_validate_resource() RETURNS TRIGGER LANGUAGE plpgsql AS $$
DECLARE root_id UUID; parent_kind TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'resources require recoverable deletion' USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF ROW(NEW.tenant_id, NEW.workspace_id, NEW.resource_id, NEW.parent_resource_id, NEW.kind, NEW.owner_principal_id)
            IS DISTINCT FROM ROW(OLD.tenant_id, OLD.workspace_id, OLD.resource_id, OLD.parent_resource_id, OLD.kind, OLD.owner_principal_id) THEN
            RAISE EXCEPTION 'resource identity and edges are immutable' USING ERRCODE = '23514';
        END IF;
        IF NEW.policy_epoch < OLD.policy_epoch THEN
            RAISE EXCEPTION 'policy epoch cannot decrease' USING ERRCODE = '23514';
        END IF;
        IF ROW(NEW.blocked, NEW.deleted, NEW.policy_version) IS DISTINCT FROM ROW(OLD.blocked, OLD.deleted, OLD.policy_version) THEN
            NEW.policy_epoch := GREATEST(NEW.policy_epoch, OLD.policy_epoch + 1);
        END IF;
        RETURN NEW;
    END IF;
    SELECT root_resource_id INTO root_id FROM policy_workspaces
        WHERE tenant_id = NEW.tenant_id AND workspace_id = NEW.workspace_id;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'workspace context unavailable' USING ERRCODE = '23503';
    END IF;
    IF NEW.resource_id = root_id THEN
        IF NEW.parent_resource_id IS NOT NULL OR NEW.kind <> 'folder' THEN
            RAISE EXCEPTION 'invalid workspace root' USING ERRCODE = '23514';
        END IF;
    ELSE
        IF NEW.parent_resource_id IS NULL THEN
            RAISE EXCEPTION 'non-root requires parent' USING ERRCODE = '23514';
        END IF;
        SELECT kind INTO parent_kind FROM policy_resources WHERE tenant_id = NEW.tenant_id
            AND workspace_id = NEW.workspace_id AND resource_id = NEW.parent_resource_id;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'parent context unavailable' USING ERRCODE = '23503';
        END IF;
        IF parent_kind <> 'folder' THEN
            RAISE EXCEPTION 'parent is not a folder' USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER policy_resource_shape BEFORE INSERT OR UPDATE OR DELETE ON policy_resources
    FOR EACH ROW EXECUTE FUNCTION policy_validate_resource();
CREATE FUNCTION policy_immutable_workspace() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF ROW(NEW.tenant_id, NEW.workspace_id, NEW.root_resource_id, NEW.owner_principal_id)
        IS DISTINCT FROM ROW(OLD.tenant_id, OLD.workspace_id, OLD.root_resource_id, OLD.owner_principal_id) THEN
        RAISE EXCEPTION 'workspace identity is immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER policy_workspace_identity BEFORE UPDATE ON policy_workspaces
    FOR EACH ROW EXECUTE FUNCTION policy_immutable_workspace();
CREATE TABLE policy_grants (
    grant_id UUID PRIMARY KEY CHECK (grant_id <> '00000000-0000-0000-0000-000000000000'),
    tenant_id UUID NOT NULL,
    workspace_id UUID NOT NULL,
    resource_id UUID NOT NULL,
    principal_id UUID NOT NULL,
    issuer_principal_id UUID NOT NULL,
    effect TEXT NOT NULL CHECK (effect IN ('allow', 'deny')),
    scope TEXT NOT NULL DEFAULT 'self' CHECK (scope = 'self'),
    policy_version SMALLINT NOT NULL DEFAULT 1 CHECK (policy_version = 1),
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    FOREIGN KEY (tenant_id, workspace_id, resource_id)
        REFERENCES policy_resources(tenant_id, workspace_id, resource_id),
    FOREIGN KEY (tenant_id, principal_id) REFERENCES policy_principals(tenant_id, principal_id),
    FOREIGN KEY (tenant_id, issuer_principal_id) REFERENCES policy_principals(tenant_id, principal_id)
);
CREATE INDEX policy_grants_context ON policy_grants(tenant_id, resource_id, principal_id);
CREATE TABLE policy_grant_actions (
    grant_id UUID NOT NULL REFERENCES policy_grants(grant_id) ON DELETE CASCADE,
    action TEXT NOT NULL CHECK (action IN ('discover', 'list', 'read', 'download', 'create', 'write',
        'rename', 'move', 'delete', 'restore_deleted', 'history.read', 'history.restore', 'share',
        'permissions.manage', 'ai.read', 'ai.write', 'ai.export', 'workspace.manage', 'membership.manage', 'audit.read')),
    PRIMARY KEY (grant_id, action)
);

-- No automatic owner grants or parent propagation. Grant changes update the
-- resource epoch in the same transaction; consumers must hold/check current policy.
CREATE FUNCTION policy_bump_grant_epoch() RETURNS TRIGGER LANGUAGE plpgsql AS $$
DECLARE target_grant UUID;
BEGIN
    IF TG_TABLE_NAME = 'policy_grants' THEN
        IF TG_OP = 'UPDATE' AND ROW(NEW.grant_id, NEW.tenant_id, NEW.workspace_id, NEW.resource_id, NEW.principal_id, NEW.issuer_principal_id)
            IS DISTINCT FROM ROW(OLD.grant_id, OLD.tenant_id, OLD.workspace_id, OLD.resource_id, OLD.principal_id, OLD.issuer_principal_id) THEN
            RAISE EXCEPTION 'grant context is immutable' USING ERRCODE = '23514';
        END IF;
        IF TG_OP = 'DELETE' THEN
            UPDATE policy_resources SET policy_epoch = policy_epoch + 1
                WHERE tenant_id = OLD.tenant_id AND resource_id = OLD.resource_id;
        ELSE
            UPDATE policy_resources SET policy_epoch = policy_epoch + 1
                WHERE tenant_id = NEW.tenant_id AND resource_id = NEW.resource_id;
        END IF;
    ELSE
        IF TG_OP = 'UPDATE' AND NEW.grant_id <> OLD.grant_id THEN
            RAISE EXCEPTION 'grant action context is immutable' USING ERRCODE = '23514';
        END IF;
        IF TG_OP = 'DELETE' THEN target_grant := OLD.grant_id;
        ELSE target_grant := NEW.grant_id; END IF;
        UPDATE policy_resources SET policy_epoch = policy_epoch + 1
            WHERE resource_id = (SELECT resource_id FROM policy_grants WHERE grant_id = target_grant);
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER policy_grant_epoch AFTER INSERT OR UPDATE OR DELETE ON policy_grants
    FOR EACH ROW EXECUTE FUNCTION policy_bump_grant_epoch();
CREATE TRIGGER policy_action_epoch AFTER INSERT OR UPDATE OR DELETE ON policy_grant_actions
    FOR EACH ROW EXECUTE FUNCTION policy_bump_grant_epoch();

CREATE FUNCTION policy_immutable_principal() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF ROW(NEW.tenant_id, NEW.principal_id, NEW.kind, NEW.user_id, NEW.sponsor_user_id)
        IS DISTINCT FROM ROW(OLD.tenant_id, OLD.principal_id, OLD.kind, OLD.user_id, OLD.sponsor_user_id) THEN
        RAISE EXCEPTION 'principal identity is immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER policy_principal_identity BEFORE UPDATE ON policy_principals
    FOR EACH ROW EXECUTE FUNCTION policy_immutable_principal();
