namespace FarmEngine.Authoring

open FarmEngine.Schemas

/// A ready-made screen a creator starts from (the Interface tab's "Add screen").
type ScreenTemplate =
    {
        Id: string
        Name: string
        /// What it is, for the picker.
        Description: string
        /// The screen as it is added: an ordinary `UiScreen`, edited like any other afterwards.
        Screen: UiScreen
    }

/// The menus a farming game usually has, written in the same widgets a creator's own screens
/// use: the backpack as a grid or a list, the crafting book, the quest log, the shop, a chest, the
/// dialogue box, the HUD, the pause menu and the title screen. Adding one puts an editable copy in
/// the project; a copy that `replaces` a built-in screen is shown in its place, so a game changes a
/// menu by editing the copy and gets the built-in one back by removing it.
///
/// Texts name the built-in interface's words (`{tr.inventory.use}`) where it has them, so a
/// template follows the player's language like the screen it stands in for.
module InterfaceTemplates =
    let private template (id: string) (name: string) (description: string) (screen: string) : ScreenTemplate =
        match Json.parse screen with
        | Ok json ->
            {
                Id = id
                Name = name
                Description = description
                Screen = SchemaJson.decodeUiScreen [] json
            }
        | Error message -> failwithf "screen template %s: %s" id message

    /// Every template, in the picker's order.
    let all: ScreenTemplate list =
        [
            template
                "backpack-grid"
                "Backpack grid"
                "The backpack as a grid of slots with a detail pane for the item under the pointer or the focus, as in most farming games."
                """
                {
                  "id": "backpack",
                  "title": "{tr.inventory.title}",
                  "replaces": "inventory",
                  "width": 720,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "slots",
                            "source": "inventory",
                            "columns": 6,
                            "count": "inventory.size",
                            "fit": true,
                            "focus": true,
                            "align": "start",
                            "slot": {
                              "itemId": "{id}",
                              "quantity": "{quantity}",
                              "tooltip": "{name}",
                              "selected": "index == local.picked",
                              "action": "set:picked={index}",
                              "focusAction": "set:picked={index}"
                            }
                          },
                          {
                            "type": "repeat",
                            "source": "inventory",
                            "filter": "index == local.picked",
                            "empty": {
                              "type": "text",
                              "text": "Choose an item to see what it does.",
                              "muted": true
                            },
                            "template": {
                              "type": "box",
                              "frame": "slot",
                              "children": [
                                {
                                  "type": "item",
                                  "itemId": "{id}",
                                  "quantity": "{quantity}"
                                },
                                {
                                  "type": "text",
                                  "text": "{description}",
                                  "muted": true,
                                  "size": "small"
                                },
                                {
                                  "type": "text",
                                  "text": "{price}",
                                  "size": "small",
                                  "color": "accentText"
                                },
                                {
                                  "type": "row",
                                  "children": [
                                    {
                                      "type": "button",
                                      "label": "{tr.inventory.use}",
                                      "action": [
                                        {
                                          "type": "useItem",
                                          "itemId": "{id}"
                                        },
                                        "close"
                                      ],
                                      "when": "canUse",
                                      "fit": true
                                    },
                                    {
                                      "type": "button",
                                      "label": "{tr.inventory.hold}",
                                      "action": "hold:{id}",
                                      "when": "canHold",
                                      "primary": "held",
                                      "fit": true
                                    },
                                    {
                                      "type": "button",
                                      "label": "{tr.inventory.wear}",
                                      "action": {
                                        "type": "wearItem",
                                        "itemId": "{id}"
                                      },
                                      "when": "canWear",
                                      "fit": true
                                    },
                                    {
                                      "type": "button",
                                      "label": "{tr.inventory.gift}",
                                      "action": {
                                        "type": "giveGift",
                                        "itemId": "{id}"
                                      },
                                      "when": "canGift",
                                      "fit": true
                                    },
                                    {
                                      "type": "spacer",
                                      "grow": 1
                                    }
                                  ],
                                  "gap": 6
                                }
                              ],
                              "padding": 12,
                              "gap": 8
                            }
                          }
                        ],
                        "gap": 16
                      },
                      {
                        "type": "repeat",
                        "source": "worn",
                        "template": {
                          "type": "row",
                          "children": [
                            {
                              "type": "text",
                              "text": "{name}",
                              "grow": 1,
                              "align": "start"
                            },
                            {
                              "type": "button",
                              "label": "{tr.inventory.takeOff}",
                              "action": {
                                "type": "takeOff",
                                "slot": "{slot}"
                              },
                              "fit": true
                            }
                          ]
                        }
                      },
                      {
                        "type": "divider"
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "text",
                            "text": "{inventory.used} / {inventory.size} · {inventory.value}",
                            "muted": true,
                            "size": "small",
                            "grow": 1,
                            "align": "start"
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 12
                  }
                }
                """
            template
                "backpack-list"
                "Backpack list"
                "The backpack as a list: each item with its description, value and what can be done with it."
                """
                {
                  "id": "backpack",
                  "title": "{tr.inventory.title}",
                  "replaces": "inventory",
                  "width": 680,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "repeat",
                        "source": "worn",
                        "template": {
                          "type": "row",
                          "children": [
                            {
                              "type": "text",
                              "text": "{name}",
                              "grow": 1,
                              "align": "start"
                            },
                            {
                              "type": "button",
                              "label": "{tr.inventory.takeOff}",
                              "action": {
                                "type": "takeOff",
                                "slot": "{slot}"
                              },
                              "fit": true
                            }
                          ]
                        }
                      },
                      {
                        "type": "repeat",
                        "source": "inventory",
                        "gap": 8,
                        "empty": {
                          "type": "column",
                          "children": [
                            {
                              "type": "text",
                              "text": "{tr.inventory.empty}",
                              "bold": true,
                              "align": "center"
                            },
                            {
                              "type": "text",
                              "text": "{tr.inventory.emptyDetail}",
                              "muted": true,
                              "align": "center"
                            }
                          ],
                          "gap": 4,
                          "padding": 24
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "row",
                              "children": [
                                {
                                  "type": "icon",
                                  "name": "{id}",
                                  "width": 36,
                                  "height": 36
                                },
                                {
                                  "type": "column",
                                  "children": [
                                    {
                                      "type": "text",
                                      "text": "{name}",
                                      "bold": true
                                    },
                                    {
                                      "type": "text",
                                      "text": "{description}",
                                      "muted": true,
                                      "size": "small"
                                    },
                                    {
                                      "type": "text",
                                      "text": "×{quantity} · {price}",
                                      "size": "small",
                                      "muted": true
                                    }
                                  ],
                                  "grow": 1,
                                  "gap": 2
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.inventory.use}",
                                  "action": [
                                    {
                                      "type": "useItem",
                                      "itemId": "{id}"
                                    },
                                    "close"
                                  ],
                                  "when": "canUse",
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.inventory.hold}",
                                  "action": "hold:{id}",
                                  "when": "canHold",
                                  "primary": "held",
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.inventory.wear}",
                                  "action": {
                                    "type": "wearItem",
                                    "itemId": "{id}"
                                  },
                                  "when": "canWear",
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.inventory.gift}",
                                  "action": {
                                    "type": "giveGift",
                                    "itemId": "{id}"
                                  },
                                  "when": "canGift",
                                  "fit": true
                                }
                              ],
                              "gap": 8
                            }
                          ],
                          "padding": 8
                        }
                      },
                      {
                        "type": "divider"
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "text",
                            "text": "{inventory.used} / {inventory.size} · {inventory.value}",
                            "muted": true,
                            "size": "small",
                            "grow": 1,
                            "align": "start"
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "crafting"
                "Crafting book"
                "Hand recipes, and those of the machine the player faces, with what each needs and why one can't be made yet."
                """
                {
                  "id": "crafting-book",
                  "title": "{tr.crafting.title}",
                  "replaces": "crafting",
                  "width": 600,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "text",
                        "text": "{facing.machine}",
                        "when": "facing.machine",
                        "bold": true
                      },
                      {
                        "type": "repeat",
                        "source": "recipes",
                        "gap": 8,
                        "empty": {
                          "type": "text",
                          "text": "{tr.crafting.title}: —",
                          "muted": true
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "row",
                              "children": [
                                {
                                  "type": "icon",
                                  "name": "{output}",
                                  "width": 36,
                                  "height": 36
                                },
                                {
                                  "type": "column",
                                  "children": [
                                    {
                                      "type": "text",
                                      "text": "{name}",
                                      "bold": true
                                    },
                                    {
                                      "type": "text",
                                      "text": "{ingredients}",
                                      "muted": true,
                                      "size": "small"
                                    },
                                    {
                                      "type": "text",
                                      "text": "{reason}",
                                      "when": "reason",
                                      "size": "small",
                                      "color": "warning"
                                    }
                                  ],
                                  "grow": 1,
                                  "gap": 2
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.crafting.craft}",
                                  "action": {
                                    "type": "craft",
                                    "recipeId": "{id}"
                                  },
                                  "when": "!machine",
                                  "enabled": "craftable",
                                  "primary": true,
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.crafting.load}",
                                  "action": {
                                    "type": "machineLoad",
                                    "recipeId": "{id}"
                                  },
                                  "when": "machine",
                                  "enabled": "craftable",
                                  "primary": true,
                                  "fit": true
                                }
                              ],
                              "gap": 10
                            }
                          ],
                          "padding": 8
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "quest-log"
                "Quest log"
                "Active quests with their objectives and rewards, then the completed ones."
                """
                {
                  "id": "quest-log",
                  "title": "{tr.quests.title}",
                  "replaces": "quests",
                  "width": 600,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "heading",
                        "text": "{tr.quests.active}"
                      },
                      {
                        "type": "repeat",
                        "source": "quests",
                        "filter": "active",
                        "gap": 8,
                        "empty": {
                          "type": "column",
                          "children": [
                            {
                              "type": "text",
                              "text": "{tr.quests.empty}",
                              "bold": true,
                              "align": "center"
                            },
                            {
                              "type": "text",
                              "text": "{tr.quests.emptyDetail}",
                              "muted": true,
                              "align": "center"
                            }
                          ],
                          "gap": 4,
                          "padding": 16
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "text",
                              "text": "{name}",
                              "bold": true,
                              "size": "large"
                            },
                            {
                              "type": "text",
                              "text": "{description}",
                              "muted": true,
                              "size": "small"
                            },
                            {
                              "type": "text",
                              "text": "{objectives}",
                              "size": "small"
                            },
                            {
                              "type": "text",
                              "text": "{rewards}",
                              "when": "rewards",
                              "size": "small",
                              "color": "accentText"
                            }
                          ],
                          "padding": 12,
                          "gap": 4
                        }
                      },
                      {
                        "type": "heading",
                        "text": "{tr.quests.completed}"
                      },
                      {
                        "type": "repeat",
                        "source": "quests",
                        "filter": "completed",
                        "gap": 4,
                        "template": {
                          "type": "text",
                          "text": "✓ {name}",
                          "muted": true
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "shop"
                "Shop counter"
                "Buying and selling on two tabs: the shop's stock with prices and what is left today, and what it buys from the backpack."
                """
                {
                  "id": "shop-counter",
                  "title": "{shop.name}",
                  "replaces": "shop",
                  "width": 600,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "tabs",
                            "tabs": [
                              {
                                "id": "buy",
                                "label": "{tr.shop.buy}"
                              },
                              {
                                "id": "sell",
                                "label": "{tr.shop.sell}",
                                "when": "shop.buys"
                              }
                            ],
                            "selected": "{local.tab || 'buy'}",
                            "grow": 1
                          },
                          {
                            "type": "text",
                            "text": "{money}",
                            "bold": true,
                            "color": "accentText",
                            "fit": true
                          }
                        ]
                      },
                      {
                        "type": "repeat",
                        "source": "shopStock",
                        "when": "(local.tab || 'buy') == 'buy'",
                        "gap": 8,
                        "empty": {
                          "type": "text",
                          "text": "{tr.shop.buy}: —",
                          "muted": true
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "row",
                              "children": [
                                {
                                  "type": "icon",
                                  "name": "{id}",
                                  "width": 36,
                                  "height": 36
                                },
                                {
                                  "type": "column",
                                  "children": [
                                    {
                                      "type": "text",
                                      "text": "{name}",
                                      "bold": true
                                    },
                                    {
                                      "type": "text",
                                      "text": "{description}",
                                      "muted": true,
                                      "size": "small"
                                    },
                                    {
                                      "type": "text",
                                      "text": "{stock} ×",
                                      "when": "limited",
                                      "size": "small",
                                      "muted": true
                                    }
                                  ],
                                  "grow": 1,
                                  "gap": 2
                                },
                                {
                                  "type": "text",
                                  "text": "{price}",
                                  "bold": true,
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.shop.buy}",
                                  "action": {
                                    "type": "buyItem",
                                    "itemId": "{id}",
                                    "quantity": 1
                                  },
                                  "enabled": "canBuy",
                                  "primary": true,
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "×5",
                                  "action": {
                                    "type": "buyItem",
                                    "itemId": "{id}",
                                    "quantity": 5
                                  },
                                  "enabled": "canBuy",
                                  "fit": true
                                }
                              ],
                              "gap": 10
                            }
                          ],
                          "padding": 8
                        }
                      },
                      {
                        "type": "repeat",
                        "source": "shopSell",
                        "when": "local.tab == 'sell'",
                        "gap": 8,
                        "empty": {
                          "type": "column",
                          "children": [
                            {
                              "type": "text",
                              "text": "{tr.shop.nothingToSell}",
                              "bold": true,
                              "align": "center"
                            },
                            {
                              "type": "text",
                              "text": "{tr.shop.nothingToSellDetail}",
                              "muted": true,
                              "align": "center"
                            }
                          ],
                          "gap": 4,
                          "padding": 16
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "row",
                              "children": [
                                {
                                  "type": "icon",
                                  "name": "{id}",
                                  "width": 36,
                                  "height": 36
                                },
                                {
                                  "type": "column",
                                  "children": [
                                    {
                                      "type": "text",
                                      "text": "{name}",
                                      "bold": true
                                    },
                                    {
                                      "type": "text",
                                      "text": "×{quantity}",
                                      "size": "small",
                                      "muted": true
                                    }
                                  ],
                                  "grow": 1,
                                  "gap": 2
                                },
                                {
                                  "type": "text",
                                  "text": "{price}",
                                  "bold": true,
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.shop.sellOne}",
                                  "action": {
                                    "type": "sellItem",
                                    "itemId": "{id}",
                                    "quantity": 1,
                                    "quality": "{quality}"
                                  },
                                  "primary": true,
                                  "fit": true
                                },
                                {
                                  "type": "button",
                                  "label": "{tr.shop.sellAll}",
                                  "action": {
                                    "type": "sellItem",
                                    "itemId": "{id}",
                                    "quantity": "{quantity}",
                                    "quality": "{quality}"
                                  },
                                  "when": "quantity > 1",
                                  "fit": true
                                }
                              ],
                              "gap": 10
                            }
                          ],
                          "padding": 8
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "chest"
                "Chest"
                "A chest or shipping bin as two grids: choose a stack to move it between the chest and the backpack."
                """
                {
                  "id": "chest",
                  "title": "{storage.name}",
                  "replaces": "storage",
                  "width": 440,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "heading",
                        "text": "{tr.storage.contents}"
                      },
                      {
                        "type": "text",
                        "text": "{tr.storage.shippingSubtitle}",
                        "when": "storage.shipping",
                        "muted": true,
                        "size": "small"
                      },
                      {
                        "type": "slots",
                        "source": "storage",
                        "columns": 8,
                        "count": "storage.slots",
                        "focus": true,
                        "slot": {
                          "itemId": "{id}",
                          "quantity": "{quantity}",
                          "tooltip": "{name}\n{price}",
                          "action": {
                            "type": "takeStoredItem",
                            "index": "{slot}",
                            "quantity": "{quantity}"
                          }
                        }
                      },
                      {
                        "type": "heading",
                        "text": "{tr.storage.inventory}"
                      },
                      {
                        "type": "slots",
                        "source": "inventory",
                        "columns": 8,
                        "count": "inventory.size",
                        "slot": {
                          "itemId": "{id}",
                          "quantity": "{quantity}",
                          "tooltip": "{name}\n{price}",
                          "action": {
                            "type": "storeItem",
                            "itemId": "{id}",
                            "quantity": "{quantity}"
                          }
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 8
                  }
                }
                """
            template
                "dialogue"
                "Dialogue box"
                "The conversation box: the speaker's portrait and name, the line, and the options as buttons (number keys still pick)."
                """
                {
                  "id": "dialogue-box",
                  "title": "",
                  "replaces": "dialogue",
                  "anchor": "bottom",
                  "y": -28,
                  "width": 680,
                  "frame": "dialogue",
                  "header": false,
                  "backdrop": false,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "portrait",
                        "npcId": "{dialogue.npc}",
                        "expression": "{dialogue.expression}",
                        "height": 64
                      },
                      {
                        "type": "text",
                        "text": "{dialogue.text}",
                        "size": 15
                      },
                      {
                        "type": "repeat",
                        "source": "dialogueOptions",
                        "gap": 6,
                        "empty": {
                          "type": "button",
                          "label": "{tr.dialogue.goodbye}",
                          "action": "close",
                          "focus": true
                        },
                        "template": {
                          "type": "button",
                          "label": "{number}. {text}",
                          "action": {
                            "type": "chooseDialogueOption",
                            "index": "{index}"
                          },
                          "focus": "index == 0"
                        }
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "hud-bar"
                "HUD bar"
                "A bar along the top: money, the date and time, the weather, energy and health, and buttons for the bag, quests, crafting and the menu."
                """
                {
                  "id": "hud",
                  "title": "HUD",
                  "kind": "overlay",
                  "replaces": "hud",
                  "anchor": "top",
                  "width": 1256,
                  "frame": "hud",
                  "root": {
                    "type": "row",
                    "children": [
                      {
                        "type": "text",
                        "text": "{money}",
                        "bold": true,
                        "color": "accentText",
                        "fit": true
                      },
                      {
                        "type": "text",
                        "text": "{clock.season} {clock.day}",
                        "fit": true
                      },
                      {
                        "type": "text",
                        "text": "{clock.weekday}",
                        "muted": true,
                        "fit": true,
                        "when": "clock.weekday"
                      },
                      {
                        "type": "text",
                        "text": "{clock.time}",
                        "bold": true,
                        "fit": true
                      },
                      {
                        "type": "text",
                        "text": "{clock.weather}",
                        "muted": true,
                        "fit": true
                      },
                      {
                        "type": "progress",
                        "value": "player.energyRatio",
                        "width": 96,
                        "height": 10,
                        "tooltip": "{player.energy} / {player.maxEnergy}"
                      },
                      {
                        "type": "progress",
                        "value": "player.healthRatio",
                        "width": 96,
                        "height": 10,
                        "color": "#e04f4f",
                        "when": "player.maxHealth",
                        "tooltip": "{player.health} / {player.maxHealth}"
                      },
                      {
                        "type": "spacer",
                        "grow": 1
                      },
                      {
                        "type": "button",
                        "label": "{inventory.used}/{inventory.size}",
                        "action": "toggle:inventory",
                        "icon": "inventory",
                        "fit": true,
                        "tooltip": "{tr.inventory.title} ({key.inventory})"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.quests}",
                        "action": "toggle:quests",
                        "icon": "quests",
                        "fit": true,
                        "tooltip": "{key.quests}"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.craft}",
                        "action": "toggle:crafting",
                        "icon": "craft",
                        "fit": true,
                        "tooltip": "{key.craft}"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.goals}",
                        "action": "toggle:goals",
                        "icon": "goals",
                        "fit": true,
                        "when": "game.hasGoals"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.mail}",
                        "action": "toggle:mail",
                        "icon": "mail",
                        "fit": true,
                        "when": "game.hasMail"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.menu}",
                        "action": "menu",
                        "icon": "menu",
                        "fit": true
                      }
                    ],
                    "gap": 14
                  }
                }
                """
            template
                "hud-corner"
                "Corner HUD"
                "A small card in a corner with money, the date and time and the energy bar; the bag, quests and crafting keep their keys."
                """
                {
                  "id": "hud",
                  "title": "HUD",
                  "kind": "overlay",
                  "replaces": "hud",
                  "anchor": "topLeft",
                  "width": 220,
                  "frame": "hud",
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "text",
                            "text": "{money}",
                            "bold": true,
                            "color": "accentText",
                            "grow": 1,
                            "align": "start"
                          },
                          {
                            "type": "button",
                            "label": "",
                            "action": "menu",
                            "icon": "menu",
                            "fit": true
                          }
                        ]
                      },
                      {
                        "type": "text",
                        "text": "{clock.season} {clock.day} · {clock.time}",
                        "size": "small"
                      },
                      {
                        "type": "progress",
                        "value": "player.energyRatio",
                        "height": 8
                      },
                      {
                        "type": "repeat",
                        "source": "properties",
                        "gap": 4,
                        "template": {
                          "type": "progress",
                          "value": "ratio",
                          "label": "{name}: {text}",
                          "height": 22
                        }
                      }
                    ],
                    "gap": 6
                  }
                }
                """
            template
                "seed-bar"
                "Seed bar"
                "A row of the first backpack slots at the bottom of the screen: choose a seed or fertilizer to hold it for planting."
                """
                {
                  "id": "seed-bar",
                  "title": "Seed bar",
                  "kind": "overlay",
                  "anchor": "bottom",
                  "y": -76,
                  "frame": "hud",
                  "root": {
                    "type": "slots",
                    "source": "inventory",
                    "limit": 8,
                    "columns": 8,
                    "size": 44,
                    "slot": {
                      "itemId": "{id}",
                      "quantity": "{quantity}",
                      "tooltip": "{name}",
                      "selected": "held",
                      "action": "hold:{id}"
                    }
                  }
                }
                """
            template
                "pause-menu"
                "Pause menu"
                "The pause menu as buttons of your own: resume, save and load, settings, and leaving the game."
                """
                {
                  "id": "pause-menu",
                  "title": "{tr.pause.title}",
                  "replaces": "pause",
                  "width": 360,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "text",
                        "text": "{game.title}",
                        "muted": true,
                        "align": "center"
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.resume}",
                        "action": "shell:resume",
                        "icon": "play",
                        "focus": true
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.save}",
                        "action": "shell:save",
                        "icon": "save",
                        "when": "game.standalone"
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.load}",
                        "action": "shell:load",
                        "icon": "folder",
                        "when": "game.standalone"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.goals}",
                        "action": "open:goals",
                        "icon": "book",
                        "when": "game.hasGoals"
                      },
                      {
                        "type": "button",
                        "label": "{tr.toolbar.mail}",
                        "action": "open:mail",
                        "icon": "mail",
                        "when": "game.hasMail"
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.settings}",
                        "action": "shell:settings",
                        "icon": "gear"
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.quitToTitle}",
                        "action": "shell:title",
                        "icon": "exit",
                        "when": "game.standalone"
                      },
                      {
                        "type": "button",
                        "label": "{tr.pause.quitGame}",
                        "action": "shell:quit",
                        "icon": "close",
                        "when": "game.standalone && game.canQuit"
                      }
                    ],
                    "gap": 8
                  }
                }
                """
            template
                "title-menu"
                "Title menu"
                "The title screen as widgets of your own: the game's name over its start scene, and the menu."
                """
                {
                  "id": "title-menu",
                  "title": "",
                  "replaces": "title",
                  "anchor": "center",
                  "width": 340,
                  "frame": "none",
                  "backdrop": false,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "text",
                        "text": "{game.title}",
                        "size": 38,
                        "bold": true,
                        "align": "center",
                        "color": "accentText"
                      },
                      {
                        "type": "text",
                        "text": "{game.version}",
                        "size": "small",
                        "muted": true,
                        "align": "center"
                      },
                      {
                        "type": "spacer",
                        "size": 12
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.continue}",
                        "action": "shell:continue",
                        "icon": "play",
                        "when": "game.hasSave",
                        "focus": true
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.newGame}",
                        "action": "shell:newGame",
                        "icon": "star",
                        "focus": "!game.hasSave"
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.load}",
                        "action": "shell:load",
                        "icon": "folder",
                        "when": "game.hasSave"
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.settings}",
                        "action": "shell:settings",
                        "icon": "gear"
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.credits}",
                        "action": "shell:credits",
                        "icon": "heart"
                      },
                      {
                        "type": "button",
                        "label": "{tr.title.quit}",
                        "action": "shell:quit",
                        "icon": "exit",
                        "when": "game.canQuit"
                      }
                    ],
                    "gap": 8
                  }
                }
                """
            template
                "mailbox"
                "Mailbox"
                "Letters, newest last, each read (and its gifts taken) with a button."
                """
                {
                  "id": "mailbox",
                  "title": "{tr.mail.title}",
                  "replaces": "mail",
                  "width": 560,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "repeat",
                        "source": "mail",
                        "gap": 8,
                        "empty": {
                          "type": "column",
                          "children": [
                            {
                              "type": "text",
                              "text": "{tr.mail.empty}",
                              "bold": true,
                              "align": "center"
                            },
                            {
                              "type": "text",
                              "text": "{tr.mail.emptyDetail}",
                              "muted": true,
                              "align": "center"
                            }
                          ],
                          "gap": 4,
                          "padding": 16
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "row",
                              "children": [
                                {
                                  "type": "column",
                                  "children": [
                                    {
                                      "type": "text",
                                      "text": "{subject}",
                                      "bold": true
                                    },
                                    {
                                      "type": "text",
                                      "text": "{from}",
                                      "when": "from",
                                      "muted": true,
                                      "size": "small"
                                    }
                                  ],
                                  "grow": 1,
                                  "gap": 2
                                },
                                {
                                  "type": "button",
                                  "label": "Read",
                                  "action": {
                                    "type": "readMail",
                                    "index": "{slot}"
                                  },
                                  "when": "!read",
                                  "primary": true,
                                  "fit": true
                                }
                              ]
                            },
                            {
                              "type": "text",
                              "text": "{text}",
                              "when": "read",
                              "size": "small"
                            }
                          ],
                          "padding": 10,
                          "gap": 6
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "journal"
                "Journal"
                "A screen of its own on the K key: skills with their progress, the people the player has met, and the game's properties."
                """
                {
                  "id": "journal",
                  "title": "Journal",
                  "hotkey": "k",
                  "width": 560,
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "heading",
                        "text": "Skills"
                      },
                      {
                        "type": "repeat",
                        "source": "skills",
                        "gap": 6,
                        "empty": {
                          "type": "text",
                          "text": "No skills yet.",
                          "muted": true
                        },
                        "template": {
                          "type": "progress",
                          "value": "ratio",
                          "label": "{name} · {level}"
                        }
                      },
                      {
                        "type": "heading",
                        "text": "People"
                      },
                      {
                        "type": "repeat",
                        "source": "relationships",
                        "layout": "grid",
                        "columns": 2,
                        "gap": 8,
                        "empty": {
                          "type": "text",
                          "text": "Nobody met yet.",
                          "muted": true
                        },
                        "template": {
                          "type": "box",
                          "frame": "slot",
                          "children": [
                            {
                              "type": "portrait",
                              "npcId": "{id}",
                              "height": 48
                            },
                            {
                              "type": "text",
                              "text": "♥ {hearts}",
                              "color": "accentText"
                            }
                          ],
                          "padding": 8,
                          "gap": 4
                        }
                      },
                      {
                        "type": "repeat",
                        "source": "properties",
                        "gap": 6,
                        "template": {
                          "type": "progress",
                          "value": "ratio",
                          "label": "{name}: {text}"
                        }
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "blank"
                "Blank screen"
                "An empty card over the game, to build a screen of your own from."
                """
                {
                  "id": "screen",
                  "title": "New screen",
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "text",
                        "text": "Hello, {player.name}!"
                      },
                      {
                        "type": "row",
                        "children": [
                          {
                            "type": "spacer",
                            "grow": 1
                          },
                          {
                            "type": "button",
                            "label": "{tr.common.close}",
                            "action": "close",
                            "primary": true,
                            "fit": true
                          }
                        ]
                      }
                    ],
                    "gap": 10
                  }
                }
                """
            template
                "blank-overlay"
                "Blank overlay"
                "An empty overlay drawn over the game while it is played, to build a HUD piece from."
                """
                {
                  "id": "overlay",
                  "title": "New overlay",
                  "kind": "overlay",
                  "anchor": "topRight",
                  "frame": "hud",
                  "root": {
                    "type": "column",
                    "children": [
                      {
                        "type": "text",
                        "text": "{money}",
                        "bold": true
                      }
                    ],
                    "gap": 6
                  }
                }
                """
        ]

    let tryFind (id: string) : ScreenTemplate option =
        all |> List.tryFind (fun template -> template.Id = id)
