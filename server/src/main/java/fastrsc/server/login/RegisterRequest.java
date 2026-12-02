package fastrsc.server.login;

import java.io.ByteArrayInputStream;
import java.io.DataInputStream;

/**
 * A custom client's registration (LoginPacketHandler.java:729-743, the inauthentic branch): the username,
 * password and email, each up to a newline; the username's characters outside the name set made spaces,
 * then sanitized as {@code CharacterCreateRequest}'s constructor does (CharacterCreateRequest.java:50-60).
 *
 * @param arrival the order the pass handed it over in, behind the username in the batch's sort
 */
public record RegisterRequest(Session session, String username, String password, String email, long arrival)
        implements ExecutorRequest {

    public static RegisterRequest parse(Session session, byte[] payload, long arrival) {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(payload));
        String user = LoginRequest.line(in).trim();
        String pass = LoginRequest.line(in).trim();
        user = user.replaceAll("[^=,\\da-zA-Z\\s]|(?<!,)\\s", " ");
        String email = LoginRequest.line(in).trim();
        return new RegisterRequest(session, Logins.sanitize(user), pass, email, arrival);
    }

    @Override
    public String orderKey() {
        return username;
    }

    /**
     * {@code isDisallowedUsername} (CharacterCreateRequest.java:317-394): a rot13 word anywhere in the name,
     * 1 read as i and 0 as o; a staff word as the whole name or set apart by a space, underscore or dash;
     * "global"; the friends list's reserved names.
     */
    public static boolean disallowed(String username, boolean canContainMod, boolean canEqualGlobal) {
        String user = username.toLowerCase().replaceAll("1", "i").replaceAll("0", "o");
        for (String word : DISALLOWED) {
            if (user.contains(rot13(word))) {
                return true;
            }
        }
        if (!canContainMod) {
            for (String word : STAFF) {
                int indexWord = user.indexOf(word);
                if (indexWord == -1) {
                    continue;
                }
                if (user.equals(word)) {
                    return true;
                } else if (user.length() <= word.length()) {
                    continue;
                }
                if (indexWord == 0) {
                    char charChk = user.charAt(indexWord + word.length());
                    if (charChk == ' ' || charChk == '_' || charChk == '-') {
                        return true;
                    }
                    continue;
                }
                char charChk = user.charAt(indexWord - 1);
                char tmpChar = user.length() == indexWord + word.length() ? ' ' : user.charAt(indexWord + word.length());
                if ((charChk == ' ' || charChk == '_' || charChk == '-') && (tmpChar == ' ' || tmpChar == '_' || tmpChar == '-')) {
                    return true;
                }
            }
        }
        if (!canEqualGlobal && user.equals("global")) {
            return true;
        }
        return user.equals("invalid_name") || user.equals("invalid name");
    }

    /** {@code StringUtil.rot13}: letters turned by 13, case kept. */
    private static String rot13(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (char c : s.toCharArray()) {
            if (c >= 'a' && c <= 'z') {
                b.append((char) ('a' + (c - 'a' + 13) % 26));
            } else if (c >= 'A' && c <= 'Z') {
                b.append((char) ('A' + (c - 'A' + 13) % 26));
            } else {
                b.append(c);
            }
        }
        return b.toString();
    }

    private static final String[] STAFF = {"m0d", "mod", "moderator", "mordorator", "admin", "administrator", "afman", "owner", "jagex",
        "java"};

    private static final String[] DISALLOWED = {
        "13vgpu", "n d  c", "n d c", "nqz1a", "nqzva", "nqzvavfgengbe", "nszna", "nubyr", "nany", "naqerj gngr", "nahf",
        "nd c", "ndc", "nefr", "nff", "nffu01r", "nffubyr", "nheben", "o d  c", "o d c", "o0are", "onyf", "onfgneq",
        "oryyraq", "ovngpu", "ovpu", "ovqra", "ovrgpuf", "ovyy pyvagba", "ovbgpu", "ovgpu", "owgpu", "oybwbo", "oybbqent",
        "obyybpx", "obaqntr", "obare", "obbo", "obbgl", "oernfg", "ohxxnxr", "ohgg", "ohgg cyht", "ohggcyht", "p.h.z",
        "p0px", "pnpx", "puvatpubat", "puvax", "puvg", "pyvg", "pbpnvar", "pbpx", "pbx", "pbaqbz", "pbba", "penc",
        "pelcgb", "phpx", "phz", "phavyvat", "phag", "q33m", "qrrm", "qvpx", "qvwpx", "qvx", "qvyqb", "qwpx",
        "qbanyq gehzc", "rwnphyng", "rerpg", "rerpgvba", "rkperzrag", "rkpergr", "snpx", "snpxvat", "snrprf", "snt",
        "snttbg", "sntbg", "snx", "snaal", "snd", "sneg", "sng junyr", "spx", "sphx", "srpx", "srx", "sryng", "srghf",
        "stg", "suhpx", "sbp", "sbrx", "sbx", "sbbx", "sberfxva", "serr cnyrfgvar", "shpx", "shpxgneq", "shvpx", "shx",
        "shxp", "shd", "shk", "tnat onat", "tnatonat", "travgny", "tbg gur onyyf", "unznf", "uvgyre", "ubbxre", "ubeavr",
        "ubeal", "ulzra", "v jnf zhgrq", "vfvf", "wntrk", "wnin", "wvunq", "whatyrohaal", "xnznyn", "xarrtebj", "xd c",
        "xd crg", "xjrre", "ynql obl", "ynqlobl", "yrfob", "yvogneq", "yvpx", "ywpx", "z0q", "znfgreongvat", "znfgheongr",
        "zvqqtrg", "zvqtrg", "zbq", "zbqrengbe", "zbqehar", "zhfgreongr", "a1tn", "a1tt", "a1te", "anxrq", "anmv", "artre",
        "arteb", "atrtru", "avt obar", "avt obarf", "avtn", "avtne", "avtre", "avtt", "avttn", "avttnu", "avttrne",
        "avttrre", "avttre", "avtttre", "avttttre", "avttbe", "avtthu", "avtthe", "avtyrg", "avte", "avten", "avcyr",
        "avddre", "aytre", "aytt", "ayttre", "ahqr", "ahgf", "bcraefp", "c33a", "c33a0e", "cnrqb", "cnrqbcuvyr", "cnagl",
        "cnff", "cnfjbeq", "crqb", "crqbcuvyr", "crr crr", "crra0e", "crrabe", "crrcrr", "cravf", "cunt", "cuhpx", "cuhx",
        "cvzc", "cvarzryba", "cvff", "cvffubyr", "cbb", "cbb cbb", "cbbc", "cbbcbb", "cbepuzbaxrl", "cbea", "cbeauho",
        "cbjregevccvat", "cerfreingvba", "cevp", "cebfgvghg", "cebfgvghgr", "cebfgvghgvba", "chppl", "chu frr", "chup",
        "chufrr", "chfv", "chff", "chffrr", "chffvrf", "chffl", "chfl", "chgva", "cjbeq", "dhrre", "enturnq", "enc1fg",
        "encr", "encre", "encvat", "encvfg", "erpghz", "erttva", "ergneq", "ergneqrq", "ergneg", "euncr", "efp qnja",
        "efp qlanfgl", "efp rzh", "efp eri", "efp eribyhgvba", "efp ina", "efp inavyyn", "efpq", "efpqnja", "efpqlanfgl",
        "efprzh", "efprzhyngvba", "efpe", "efperi", "efpi", "efpina", "efpinavyyn", "efcvfg", "fnaqavttre", "fpuvg",
        "fperj", "fpebghz", "frzra", "frk", "frk7", "fu1g", "fung", "fur znyr", "furznyr", "furg", "fuvg", "fuwg",
        "fuybat", "fug", "fugv", "fvrnt urvy", "fvrt urvy", "fvug", "fynt", "fyncre", "fyvg", "fybcrurnq", "fyhg", "fzrt",
        "favttre", "fbsggg", "fcnax", "fcnfgvp", "fcrnepuhpxre", "fcrez", "fcvp", "fchax", "fgnyva", "fgnyx", "fhpx",
        "fhvpvqny", "fhvpvqr", "gnvag", "gnzcba", "grfgvpyr", "guebo", "gvg", "gvgf", "gwgf", "gbzjnat", "genavr",
        "genaavr", "genaavrf", "genaal", "genaftraqre", "genafftraqre", "genafirfgvgr", "genal", "gehzc", "gheq", "gjng",
        "haqerff", "he fb fnq", "hevangr", "hevar", "inqtr", "inttvan", "intvan", "intbb", "ivoengbe", "ivetva", "jnat",
        "jnax", "jnaxvat", "jrrq", "jryphz", "junyr phz", "junyrphz", "juber", "jvyyl", "jbc", "mvccreurnq"
    };
}
