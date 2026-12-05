package fastrsc.content.api.content.market;

import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code Market} (com/openrsc/server/content/market/Market.java): a view of the engine's
 * ({@code fastrsc.server.market.Market}), which queues each task and runs them between ticks.
 */
public class Market {

    private final fastrsc.server.market.Market market;


    public Market(fastrsc.server.market.Market market) {
        this.market = market;
    }

    /** Market.java's {@code addPlayerCollectItemsTask}: the engine's. */
    public void addPlayerCollectItemsTask(Player player) {
        market.addPlayerCollectItemsTask(player.engine());
    }

    /** {@code ActionSender.sendOpenAuctionHouse}'s task (ActionSender.java:2295-2297): the engine's. */
    public void addRequestOpenAuctionHouseTask(Player player) {
        market.addRequestOpenAuctionHouseTask(player.engine());
    }
}
