// The viewer's public surface for embedding. World assets come from the static /api/* tree the host
// serves; live entity data is fed through World3DView's props, and control through configureViewerHost.
export {World3DView} from "./World3DView";
export type {MenuLine, World3DHandle, World3DViewProps} from "./World3DView";
export type {CardRow} from "./picked";
export {npcDetailRows} from "./npcDetails";
export {idRow} from "./idRow";
export {VirtualClock} from "./capture";
export type {PickedEntity, PickedItem} from "./picked";
export type {TileMenu, TileMenuEntry} from "./tileMenu";
export {OVERLAY_BAND, boxPerimeter, drapeGate, overlay} from "./World3DOverlays";
export {fetchFloorComponents} from "./World3DComponents";
export type {FloorComponents} from "./World3DComponents";
export type {OverlayContext, ViewerOverlay} from "./World3DOverlays";
export {dashed, pathOverlay, predictedOverlay, screenFloor} from "./World3DPaths";
export {transportsOverlay} from "./World3DTransports";
export type {TransportMarks} from "./World3DTransports";
export {
    arcPoints,
    fetchTransports,
    placeOfPick,
    TRANSPORT_COLOUR,
    TRANSPORT_WORD,
    dotColour,
    transportHoverText,
    routeLine,
    landingText,
    TRANSPORT_VERB,
    routeLink,
    dotLinks,
    drawnLink,
    arrowHead,
} from "./transportPlaces";
export type {LitRoute, TransportKind, TransportLink, TransportPlace, TransportRoute} from "./transportPlaces";
export {fetchFloorDanger} from "./World3DDanger";
export {wildernessBlankOverlay} from "./World3DWildernessBlank";
export {
    FOG_CLOUD_SIZE,
    FOG_DEFAULTS,
    FOG_MAX_LAYERS,
    fogClearings,
    fogCloud,
    fogLook,
    fogLookRevision,
    setFogLook,
    watchFogLook,
    type FogClearing,
    type FogLook,
} from "./fog";
export {WILDERNESS_LINE_X, wildernessLevelEdges, wildernessStrideFor} from "./World3DWilderness";
export {inHiddenTiles} from "./hiddenTiles";
export type {HiddenTiles} from "./hiddenTiles";
export type {FloorDanger} from "./World3DDanger";
export type {PathPoint} from "./World3DPaths";
export {enginePlanPoints} from "./planner/enginePlan";
export {TAG_BAND} from "./World3DTags";
export type {TagPool} from "./World3DTags";
export type {Ribbon, Chain as SightChain} from "./World3DSight";
export {sightOutlines} from "./World3DSight";
export {floorIndexForKey} from "./World3DView";
export {
    asset,
    configureViewerHost,
    fetchLandExtent,
    fetchNpcDefs,
    fetchNpcSpawns,
    fetchObjectLibraryIndex,
    fetchScenery,
    formatAppearance,
    onAssetsChange,
    parseAppearance,
    perAssets,
    perAssetsKeyed,
    setAssetRoot,
    setHostOwnPaths,
} from "./api";
export type {Observer, WorldEntities} from "./api";
export {REQUIRED_BAKE_VERSION, fetchWorldMeshManifest} from "./api";
export {RSC_BLACK, randomRscColor, stripRscMarkup, tokenizeRscMarkup} from "./rscMarkup";
export {RSC_TAB_ALL, RSC_TAB_LABELS, RSC_TAB_PRIVATE, RSC_TYPE_COLOUR, rscTabForType} from "./rscChrome";
export {
    DEFAULT_POLICY,
    PlannerPanel,
    freshState,
    maxedState,
    samePolicy,
    skillLabel,
    toPlanRequest,
} from "./planner/PlannerPanel";
export type {PlannerBot, PlannerCopySource, PlannerRequestState} from "./planner/PlannerPanel";
export {LoadoutTable, itemRows, loadoutOf, rowKey} from "./planner/LoadoutTable";
export type {LoadoutRows, PlannerRow} from "./planner/LoadoutTable";
export * from "./planner/plannerModel";
export type * from "./planner/plannerApi";
export {latestSlot} from "./planner/latestSlot";
export {usePlannerPreview} from "./planner/usePlannerPreview";
export {usePlannerSession, useSettledTile} from "./planner/usePlannerSession";
export type {PlannerSessionBot} from "./planner/usePlannerSession";
export {useDefaultPolicy} from "./planner/useDefaultPolicy";
export {stateFromAccount} from "./planner/accountState";
export type {PlannerAccountView} from "./planner/accountState";
export {fetchPlannerInputs, httpPlannerHost, planRoute, previewRoute} from "./planner/httpPlannerHost";
export {usePlannerUrlSync} from "./planner/plannerUrl";
export {routeEndsOverlay} from "./planner/routeEndsOverlay";
export {ItemIcon, ITEM_GAME_SCALE, getItemAtlas, preloadItemAtlas} from "./ItemIcon";
export {showsStackCount, stackCountLabel, type StackCountLabel} from "./stackCount";
export {NpcIcon, ObjectIcon} from "./NpcIcon";
export {SkillIcon, SpriteIcon} from "./SkillIcon";
export {HP_BAR_STEPS, hitsShare, OVERHEAD_MS, shownUntil} from "./overheadTiming";
export {SearchBox} from "./search/SearchBox";
export {Icon} from "./ui/icons";
export {ClearableInput} from "./ui/ClearableInput";
export {
    cameraFromUrl,
    clearCamera,
    compassCamera,
    fitCamera,
    HOME_PITCH,
    HOME_YAW,
    PHONE_SIDE_PX,
    sameCamera,
    writeCamera,
} from "./camera";
export {gridBars, landCamera, useOpeningCamera, type ViewBars} from "./landCamera";
export {type LayoutClass, useLayoutClass} from "./ui/useLayoutClass";
export {CameraRail, FLOOR_ORDER, floorStep, FreeCameraButton, ViewToggle, type ViewKind} from "./ui/CameraRail";
export type {IconName} from "./ui/icons";
export {LABEL_FILL, NO_MARKS, searchOverlay} from "./search/searchOverlay";
export type {SearchMarks} from "./search/searchOverlay";
export {FLOOR_NAME, npcEntries, playerEntries} from "./search/worldSearch";
export type {SearchEntry, TileBox} from "./search/worldSearch";
export type {SharedCamera, ViewLoading} from "./World3DView";
export type {ItemAtlasIndex} from "./ItemIcon";
export {useStoredState} from "./useStoredState";
export {BottomSheet, type SheetSnap} from "./ui/BottomSheet";
export {Panel, Switches, type SwitchRow} from "./ui/Panel";
export {ViewSwitches, type World3DToggles, world3dTogglesFromUrl} from "./ui/ViewSwitches";
export {type CardBox, placeCard} from "./cardPlace";
export {RouteCard, RouteRows} from "./RouteRows";
export * from "./liveDoors";
export {type Settled, settled, useSettled} from "./settled";
export {type ObjectDef, objectDefs, useObjectDefs} from "./useObjectDefs";
export * from "./useTransports";
export {FloatingWindow} from "./FloatingWindow";
export type {WindowAnchor} from "./FloatingWindow";
export type {
    BotPosition,
    MapEntity,
    NpcDefInfo,
    NpcRespawn,
    NpcSpawnInfo,
    ObjectRespawn,
    RoutePoint,
    TrailPoint,
    InteractAction,
    UsedItem,
    SceneryPlacement,
    SceneryAtlasIndex,
    SceneryAtlasEntry,
} from "./api";
export {fetchSpriteSheet} from "./api";
export type {SpriteBox, SpriteSheet} from "./api";
export {spriteCss} from "./spriteCss";
export {boundaryCentre, covers as footprintCovers, footCentre, footprint} from "./footprint";
export type {Footprint} from "./footprint";
export {selectionOverlay} from "./selectionOverlay";
export {
    bubbleLook,
    BUBBLE_CAP,
    BUBBLE_SHOWN_MS,
    type BubbleLook,
    TeleportBubbles,
    teleportBubblesOverlay,
    TILE_UNITS,
} from "./teleportBubbles";
export {mobKey, WorldProjectiles, type WorldShot} from "./worldProjectiles";
export {PROJECTILE_FLIGHT_MS, type ProjectileFlight} from "./World3DProjectiles";
export {lockPageZoom, usePageLock} from "./ui/pageLock";
export {viewportHeight} from "./viewportHeight";
export {groundItemHover, groundItemName, nameGroundItems} from "./groundItemText";
export {WORN_SLOTS, wornSlots, type WornItem, type WornSlot} from "./wornSlots";
export {
    drawPortrait,
    portrait,
    portraitNow,
    preloadPlayerPortraits,
    type PortraitImage,
    type PortraitSource,
} from "./portraits";
export {thousands, wholeThousands} from "./numbers";
export {fetchDoorData} from "./World3DDoors";
export {copyWithFlash} from "./ui/copyFlash";
export {DataTips, flashAt, Tooltip, type TooltipProps} from "./ui/Tooltip";
export {
    focusKey,
    focusOfKey,
    FOCUS_PARAM,
    type NpcFocus,
    npcFocus,
    readFocus,
    type ResolvedNpc,
    resolveNpc,
    type Selection,
    selectionOf,
    spawnsByIndex,
    writeFocus,
} from "./npcFocus";
export {markLabel} from "./search/markLabel";
export {followTarget, type FollowTarget, sameSelected, stillTile} from "./follow";
export {
    dotsToDraw,
    isLit,
    npcOwnerTiles,
    ownerKeyOf,
    ownerPick,
    ownerTiles,
    routesOf,
    transportOwners,
} from "./transportOwners";
export type {BoundaryAt, OwnedRoute, TransportDot, TransportOwner, TransportOwners} from "./transportOwners";
export {
    differingEdges,
    differingObjects,
    edgeKey as sceneryEdgeKey,
    edgeOverrides,
    objectOverrides,
    tileKey as sceneryTileKey,
} from "./sceneryOverlay";
export type {LiveSceneryRow, SceneryOverride} from "./sceneryOverlay";
// The overlay's tokens and look, for every host: last, so they follow the components' own sheets.
import "./ui/tokens.css";
import "./ui/overlay.css";
