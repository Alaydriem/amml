// What the launcher knows of the amml hub: the MCP address and this node's role (hub, member, off or stalled).
export interface HubStatus {
    url: string;
    role: string;
}
