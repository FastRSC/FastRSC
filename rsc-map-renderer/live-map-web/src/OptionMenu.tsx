import "./windows.css";

/**
 * The options a dialogue offers, shown in the game's colour, in its order.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L3666-L3682">mudclient.drawDialogOptionsMenu</a>
 */
export function OptionMenu({options}: {options: readonly string[]}) {
    return (
        <div className="item-window option-menu" role="dialog" aria-label="options">
            <ol className="option-menu-list">
                {options.map((o, i) => (
                    <li key={i}>{o}</li>
                ))}
            </ol>
        </div>
    );
}
