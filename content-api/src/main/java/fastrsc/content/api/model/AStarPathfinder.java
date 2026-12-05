package fastrsc.content.api.model;

import fastrsc.content.api.model.world.World;
import fastrsc.content.api.model.world.region.TileValue;
import fastrsc.content.api.util.rsc.CollisionFlag;
import java.util.ArrayList;

/**
 * Upstream's {@code AStarPathfinder} (com/openrsc/server/model/AStarPathfinder.java), without its debug panel: a search over
 * the square of {@code depth} around the start, its x mirrored as the world's runs west, on the tiles' walls and full
 * blocks as they stand. Each node is opened in its neighbours' fixed order, the next taken as the least total cost, a tie
 * to the lesser cost so far, the first found of equals (AStarPathfinder.java:104-116).
 */
public class AStarPathfinder {

    static final int basicCost = 10;
    static final int diagCost = 14;
    private final int depth;
    private Node[][] costBoard = null;
    private final Point worldStart;
    private final Point pointStart;
    private final Point pointEnd;
    private Path path;
    private final ArrayList<Node> openNodes = new ArrayList<>();
    private final ArrayList<Node> closedNodes = new ArrayList<>();

    /** AStarPathfinder.java:32-46. */
    public AStarPathfinder(World world, Point start, Point end, int depth) {
        this.worldStart = start;
        this.pointStart = new Point(depth, depth);
        this.pointEnd = new Point((start.getX() + depth) - end.getX(), end.getY() - (start.getY() - depth));
        this.depth = depth;
        this.generateTraversalInfo(world, start, depth);
    }

    public void feedPath(Path path) {
        this.path = path;
    }

    /** AStarPathfinder.java:51-92: a fully blocked tile closes its neighbours' sides to it, any other its own walls. */
    public void generateTraversalInfo(World world, Point center, int depth) {
        if (depth < 1) {
            return;
        }
        costBoard = new Node[2 * depth + 1][2 * depth + 1];
        initBoard(costBoard);
        int curposx;
        int curposy;
        for (int x = -depth; x <= depth; x++) {
            for (int y = -depth; y <= depth; y++) {
                TileValue tile = world.getTile(center.getX() - x, center.getY() + y);
                if (tile == null) {
                    continue;
                }
                curposx = x + depth;
                curposy = y + depth;
                if ((tile.traversalMask & (CollisionFlag.FULL_BLOCK_A | CollisionFlag.FULL_BLOCK_B | CollisionFlag.FULL_BLOCK_C)) != 0) {
                    if (y < depth) {
                        costBoard[curposx][curposy + 1].northBlocked = true;
                    }
                    if (x > -depth) {
                        costBoard[curposx - 1][curposy].eastBlocked = true;
                    }
                    if (y > -depth) {
                        costBoard[curposx][curposy - 1].southBlocked = true;
                    }
                    if (x < depth) {
                        costBoard[curposx + 1][curposy].westBlocked = true;
                    }
                } else {
                    if (!costBoard[curposx][curposy].southBlocked) {
                        costBoard[curposx][curposy].southBlocked = (tile.traversalMask & CollisionFlag.SOUTH_BLOCKED) != 0;
                    }
                    if (!costBoard[curposx][curposy].westBlocked) {
                        costBoard[curposx][curposy].westBlocked = (tile.traversalMask & CollisionFlag.WEST_BLOCKED) != 0;
                    }
                    if (!costBoard[curposx][curposy].northBlocked) {
                        costBoard[curposx][curposy].northBlocked = (tile.traversalMask & CollisionFlag.NORTH_BLOCKED) != 0;
                    }
                    if (!costBoard[curposx][curposy].eastBlocked) {
                        costBoard[curposx][curposy].eastBlocked = (tile.traversalMask & CollisionFlag.EAST_BLOCKED) != 0;
                    }
                }
            }
        }
    }

    private int calcDistance(Point one, Point two) {
        int xdiff = Math.abs(one.getX() - two.getX());
        int ydiff = Math.abs(one.getY() - two.getY());
        int shortL = xdiff > ydiff ? ydiff : xdiff;
        int longL = xdiff > ydiff ? xdiff : ydiff;
        return shortL * diagCost + (longL - shortL) * basicCost;
    }

    public Node findNextNode() {
        int minimum = Integer.MAX_VALUE;
        Node minNode = null;
        for (Node node : openNodes) {
            if (node.hCost < minimum) {
                minimum = node.hCost;
                minNode = node;
            } else if (node.hCost == minimum && node.fCost < minNode.fCost) {
                minNode = node;
            }
        }
        return minNode;
    }

    /** AStarPathfinder.java:118-133: each node back from the end put at the path's front, the start's left out. */
    private Path buildPath() {
        Point parent = closedNodes.get(closedNodes.size() - 1).parent;
        Node endNode = costBoard[parent.getX()][parent.getY()];
        while (endNode != null) {
            int worldX = worldStart.getX() + depth - endNode.position.getX();
            int worldY = worldStart.getY() - depth + endNode.position.getY();
            if (endNode.parent == null) {
                endNode = null;
            } else {
                path.addDirect(worldX, worldY);
                endNode = costBoard[endNode.parent.getX()][endNode.parent.getY()];
            }
        }
        return path;
    }

    /** AStarPathfinder.java:135-174: none for a start on the end or no way there. */
    public Path findPath() {
        if (depth < 1) {
            return null;
        }
        if (pointStart.getX() == pointEnd.getX() && pointStart.getY() == pointEnd.getY()) {
            return null;
        }
        costBoard[depth][depth].selectNode();
        while (true) {
            Node next = findNextNode();
            if (next == null) {
                return null;
            }
            if (next.position.getX() == pointEnd.getX() && next.position.getY() == pointEnd.getY()) {
                closedNodes.add(next);
                return buildPath();
            }
            next.selectNode();
        }
    }

    private void initBoard(Node[][] board) {
        if (board == null) {
            return;
        }
        for (int i = 0; i < board[0].length; i++) {
            for (int j = 0; j < board[0].length; j++) {
                board[i][j] = new Node(i, j);
            }
        }
    }

    /** AStarPathfinder.java:187-228: a diagonal open only through both of its sides. */
    public boolean diagBlocked(Node node, AdjacentDirection dir) {
        Node neighbor1;
        Node neighbor2;
        if (dir == AdjacentDirection.SOUTHWEST) {
            neighbor1 = node.getNeighbor(AdjacentDirection.WEST);
            if (neighbor1 != null) {
                neighbor2 = node.getNeighbor(AdjacentDirection.SOUTH);
                if (neighbor2 != null && !neighbor1.southBlocked && !neighbor2.westBlocked) {
                    return false;
                }
            }
        } else if (dir == AdjacentDirection.NORTHWEST) {
            neighbor1 = node.getNeighbor(AdjacentDirection.WEST);
            if (neighbor1 != null) {
                neighbor2 = node.getNeighbor(AdjacentDirection.NORTH);
                if (neighbor2 != null && !neighbor1.northBlocked && !neighbor2.westBlocked) {
                    return false;
                }
            }
        } else if (dir == AdjacentDirection.NORTHEAST) {
            neighbor1 = node.getNeighbor(AdjacentDirection.EAST);
            if (neighbor1 != null) {
                neighbor2 = node.getNeighbor(AdjacentDirection.NORTH);
                if (neighbor2 != null && !neighbor1.northBlocked && !neighbor2.eastBlocked) {
                    return false;
                }
            }
        } else if (dir == AdjacentDirection.SOUTHEAST) {
            neighbor1 = node.getNeighbor(AdjacentDirection.EAST);
            if (neighbor1 != null) {
                neighbor2 = node.getNeighbor(AdjacentDirection.SOUTH);
                if (neighbor2 != null && !neighbor1.southBlocked && !neighbor2.eastBlocked) {
                    return false;
                }
            }
        }
        return true;
    }

    public class Node {
        int fCost;
        int gCost;
        int hCost;
        NodeState state;
        boolean southBlocked = false;
        boolean northBlocked = false;
        boolean westBlocked = false;
        boolean eastBlocked = false;
        public Point position;
        Point parent;

        public Node(int x, int y) {
            position = new Point(x, y);
            state = NodeState.INIT;
        }

        /** AStarPathfinder.java:254-270: first reached it opens; a cheaper way later takes over, as does an equal one. */
        public void update(Node node, int cost) {
            if (this.state == NodeState.INIT) {
                this.state = NodeState.OPEN;
                this.fCost = node.fCost + cost;
                gCost = calcDistance(this.position, pointEnd);
                openNodes.add(this);
            } else if (this.state == NodeState.CLOSED) {
                return;
            } else {
                int newFcost = node.fCost + cost;
                if (newFcost > this.fCost) {
                    return;
                }
                this.fCost = newFcost;
            }
            hCost = fCost + gCost;
            this.parent = node.position;
        }

        public Node getNeighbor(AdjacentDirection dir) {
            int x = position.getX();
            int y = position.getY();
            return switch (dir) {
                case SOUTH -> y < 2 * depth ? costBoard[x][y + 1] : null;
                case SOUTHWEST -> y < 2 * depth && x > 0 ? costBoard[x - 1][y + 1] : null;
                case WEST -> x > 0 ? costBoard[x - 1][y] : null;
                case NORTHWEST -> y > 0 && x > 0 ? costBoard[x - 1][y - 1] : null;
                case NORTH -> y > 0 ? costBoard[x][y - 1] : null;
                case NORTHEAST -> y > 0 && x < 2 * depth ? costBoard[x + 1][y - 1] : null;
                case EAST -> x < 2 * depth ? costBoard[x + 1][y] : null;
                case SOUTHEAST -> y < 2 * depth && x < 2 * depth ? costBoard[x + 1][y + 1] : null;
            };
        }

        /** AStarPathfinder.java:326-354: closed, then the sides and the diagonals updated in that order. */
        private void selectNode() {
            if (state == NodeState.OPEN) {
                openNodes.remove(this);
            }
            state = NodeState.CLOSED;
            closedNodes.add(this);
            Node neighbor;
            if (!southBlocked && (neighbor = getNeighbor(AdjacentDirection.SOUTH)) != null) {
                neighbor.update(this, basicCost);
            }
            if (!westBlocked && (neighbor = getNeighbor(AdjacentDirection.WEST)) != null) {
                neighbor.update(this, basicCost);
            }
            if (!northBlocked && (neighbor = getNeighbor(AdjacentDirection.NORTH)) != null) {
                neighbor.update(this, basicCost);
            }
            if (!eastBlocked && (neighbor = getNeighbor(AdjacentDirection.EAST)) != null) {
                neighbor.update(this, basicCost);
            }
            if (!(southBlocked || westBlocked) && !diagBlocked(this, AdjacentDirection.SOUTHWEST)
                    && (neighbor = getNeighbor(AdjacentDirection.SOUTHWEST)) != null) {
                neighbor.update(this, diagCost);
            }
            if (!(northBlocked || westBlocked) && !diagBlocked(this, AdjacentDirection.NORTHWEST)
                    && (neighbor = getNeighbor(AdjacentDirection.NORTHWEST)) != null) {
                neighbor.update(this, diagCost);
            }
            if (!(northBlocked || eastBlocked) && !diagBlocked(this, AdjacentDirection.NORTHEAST)
                    && (neighbor = getNeighbor(AdjacentDirection.NORTHEAST)) != null) {
                neighbor.update(this, diagCost);
            }
            if (!(southBlocked || eastBlocked) && !diagBlocked(this, AdjacentDirection.SOUTHEAST)
                    && (neighbor = getNeighbor(AdjacentDirection.SOUTHEAST)) != null) {
                neighbor.update(this, diagCost);
            }
        }
    }

    public enum NodeState {
        INIT, OPEN, CLOSED
    }

    public enum AdjacentDirection {
        SOUTH, SOUTHWEST, WEST, NORTHWEST, NORTH, NORTHEAST, EAST, SOUTHEAST
    }
}
