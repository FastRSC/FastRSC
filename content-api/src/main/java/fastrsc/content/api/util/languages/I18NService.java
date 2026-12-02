package fastrsc.content.api.util.languages;

import fastrsc.content.api.model.entity.player.Player;
import java.net.MalformedURLException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.ResourceBundle;

/**
 * Upstream's {@code I18NService} (util/languages/I18NService.java): the message bundles in the data
 * root's {@code conf/server/languages}, looked up with the JDK's {@code ResourceBundle} as upstream does,
 * so the locales' fallback chains are the same.
 */
public final class I18NService {

    private final ResourceBundle baseAuthenticBundle;
    private final ResourceBundle baseMaleBundle;
    private final ResourceBundle baseFemaleBundle;
    private final ResourceBundle baseFemaleFixedBundle;
    private final ResourceBundle baseGenderNeutralBundle;
    private final ResourceBundle customBundle;
    private final ResourceBundle customMaleBundle;
    private final ResourceBundle customFemaleBundle;
    private final ResourceBundle customGenderNeutralBundle;

    /** I18NService.java:39-64, with {@code CONFIG_DIR} (ServerConfiguration.java:86) under the data root. */
    public I18NService(Path dataRoot) {
        Locale enUK = Locale.of("en", "UK");
        Locale enUKMale = Locale.of("en", "UK", "male");
        Locale enUKFemale = Locale.of("en", "UK", "female");
        Locale enUKFemaleNoMisgender = Locale.of("en", "UK", "female_no_misgender");
        Locale enUKGenderNeutral = Locale.of("en", "UK", "gender_neutral");
        URL[] urls;
        try {
            urls = new URL[] {dataRoot.resolve("conf").resolve("server").resolve("languages").toUri().toURL()};
        } catch (MalformedURLException e) {
            throw new IllegalStateException(e);
        }
        ClassLoader loader = new URLClassLoader(urls);
        baseAuthenticBundle = ResourceBundle.getBundle("AuthenticMessages", enUK, loader);
        baseMaleBundle = ResourceBundle.getBundle("AuthenticMessages", enUKMale, loader);
        baseFemaleBundle = ResourceBundle.getBundle("AuthenticMessages", enUKFemale, loader);
        baseFemaleFixedBundle = ResourceBundle.getBundle("AuthenticMessages", enUKFemaleNoMisgender, loader);
        baseGenderNeutralBundle = ResourceBundle.getBundle("AuthenticMessages", enUKGenderNeutral, loader);
        customBundle = ResourceBundle.getBundle("CustomMessages", enUK, loader);
        customMaleBundle = ResourceBundle.getBundle("CustomMessages", enUKMale, loader);
        customFemaleBundle = ResourceBundle.getBundle("CustomMessages", enUKFemale, loader);
        customGenderNeutralBundle = ResourceBundle.getBundle("CustomMessages", enUKGenderNeutral, loader);
    }

    /** I18NService.java:70-75: the text after its two-character type prefix, the player's name in. */
    public String getText(String key, Player player) {
        return getMez(key, player)
            .substring(2)
            .replaceAll("%USERNAME%", player.getUsername())
            .replaceAll("&nbsp;", " ");
    }

    /** I18NService.java:89-103: the player's custom bundle, then its authentic one, then the base. */
    public String getMez(String key, Player player) {
        if (null == player) {
            return getMezFromBase(key);
        }
        try {
            return resolveBundle(player, false).getString(key);
        } catch (MissingResourceException ex) {
            try {
                return resolveBundle(player, true).getString(key);
            } catch (MissingResourceException ex2) {
                return getMezFromBase(key);
            }
        }
    }

    /** I18NService.java:105-115. */
    public String getMezFromBase(String key) {
        try {
            return baseAuthenticBundle.getString(key);
        } catch (MissingResourceException ex3) {
            try {
                return customBundle.getString(key);
            } catch (MissingResourceException ex4) {
                return "0;Cabbage: " + key;
            }
        }
    }

    /**
     * I18NService.java:117-146: {@code custom} picks the authentic bundles and its absence the custom
     * ones, the names upstream gives them crossed.
     */
    private ResourceBundle resolveBundle(Player player, boolean custom) {
        PreferredLanguage language = player.getPreferredLanguage();
        if (language == PreferredLanguage.NONE_SET) {
            language = pickLikelyLanguage(player);
        }
        if (custom) {
            switch (language) {
                case ENGLISH_UK_MALE:
                    return baseMaleBundle;
                case ENGLISH_UK_FEMALE:
                    return baseFemaleBundle;
                case ENGLISH_UK_FEMALE_FIXED:
                    return baseFemaleFixedBundle;
                case ENGLISH_UK_GENDER_NEUTRAL:
                    return baseGenderNeutralBundle;
                default:
                    break;
            }
            return baseGenderNeutralBundle;
        } else {
            switch (language) {
                case ENGLISH_UK_MALE:
                    return customMaleBundle;
                case ENGLISH_UK_FEMALE:
                case ENGLISH_UK_FEMALE_FIXED:
                    return customFemaleBundle;
                case ENGLISH_UK_GENDER_NEUTRAL:
                    return customGenderNeutralBundle;
                default:
                    break;
            }
            return customGenderNeutralBundle;
        }
    }

    /** I18NService.java:148-156. */
    private PreferredLanguage pickLikelyLanguage(Player player) {
        if (player.isMale()) {
            return PreferredLanguage.ENGLISH_UK_MALE;
        }
        if (player.getConfig().WANT_CUSTOM_SPRITES) {
            return PreferredLanguage.ENGLISH_UK_FEMALE_FIXED;
        }
        return PreferredLanguage.ENGLISH_UK_FEMALE;
    }
}
