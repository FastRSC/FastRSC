/** A lit search entry's name in the world: `plain`, the public's, its title alone; staff's with its NPC's ids. */
export function markLabel(e: {title: string; npc: {id: number; serverIndex: number} | null}, plain: boolean): string {
    return e.npc && !plain ? `${e.title} (${e.npc.id}) #${e.npc.serverIndex}` : e.title;
}
