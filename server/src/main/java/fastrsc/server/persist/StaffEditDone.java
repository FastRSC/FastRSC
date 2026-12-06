package fastrsc.server.persist;

/**
 * A staff edit a world made to its player (docs/staff-edits.md §4), which every save of the player carries until one
 * commits: a store that keeps staff edits marks the edit made in that save's transaction, with the character as the edit
 * left it, and only while the edit is still the one posted ({@code attempt}) and not yet marked.
 *
 * @param before what the edit read, a JSON object
 * @param after what it left, a JSON object
 * @param line the line its outcome shows
 */
public record StaffEditDone(String requestId, int attempt, String before, String after, String line) {}
