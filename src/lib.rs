//! Reward NFT Factory Contract
//!
//! 奖品NFT工厂合约：根据 reward-types 中定义的奖品类型，动态实例化不同类型的奖品NFT合约
//!
//! 核心功能：
//! - 根据 RewardType 创建对应的奖品NFT合约实例
//! - 管理奖品NFT合约实例的生命周期
//! - 提供统一的创建和管理接口
//! - 支持多种奖品类型和元数据
//!
//! 支持的奖品类型：
//! - SingleReward: 单一奖品NFT
//! - MultiReward: 多奖品NFT
//! - HierarchicalReward: 分层奖品NFT
//! - CompensationReward: 补偿奖品NFT
//! - PokerReward: 扑克牌奖品NFT

use cosmwasm_std::{
    entry_point, to_json_binary, Binary, Deps, DepsMut, Env, MessageInfo, 
    Response, StdResult, Addr, StdError, Timestamp, Uint128, WasmMsg
};
use cosmwasm_schema::{cw_serde, QueryResponses};
use cw_storage_plus::{Item, Map, PrimaryKey, KeyDeserialize, Bound, Key};
use cw2::set_contract_version;

// 使用共享接口
use shared_interfaces::{
    VotingReward
};

// 使用奖品类型
use decentralized_decision_types::{
    LotterySessionInfo, DistributionStrategy as RewardDistributionStrategy
};

// 版本信息
const CONTRACT_NAME: &str = "reward-nft-factory";
const CONTRACT_VERSION: &str = "0.1.0";

// ==================== 消息定义 ====================

#[cw_serde]
/// 奖品NFT工厂实例化消息
pub struct InstantiateMsg {
    pub admin: String,
    pub fee_amount: Option<Uint128>,
    pub max_contracts_per_creator: Option<u32>,
    pub supported_networks: Vec<String>,
}

#[cw_serde]
/// 奖品NFT合约实例化消息
pub struct RewardNftInstantiateMsg {
    pub admin: String,
    pub name: String,
    pub symbol: String,
}

#[cw_serde]
/// 奖品NFT工厂执行消息
pub enum ExecuteMsg {
    // 创建新的奖品NFT合约实例
    CreateRewardNftContract {
        reward_type: RewardType,
        config: RewardNftConfig,
        session_info: LotterySessionInfo,
        metadata: RewardContractMetadata,
    },
    
    // 更新奖品NFT合约实例配置
    UpdateRewardContractConfig {
        contract_addr: String,
        config: RewardNftConfig,
    },
    
    // 注册新的奖品类型
    RegisterRewardType {
        reward_type: RewardType,
        contract_code_id: u64,
        version: String,
        description: String,
        supported_features: Vec<String>,
    },
    
    // 暂停/恢复奖品NFT合约实例
    PauseRewardContract { contract_addr: String },
    ResumeRewardContract { contract_addr: String },
    
    // 销毁奖品NFT合约实例
    DestroyRewardContract { contract_addr: String },
    
    // 更新工厂配置
    UpdateFactoryConfig {
        fee_amount: Option<Uint128>,
        max_contracts_per_creator: Option<u32>,
        supported_networks: Option<Vec<String>>,
    },
}

#[cw_serde]
#[derive(QueryResponses)]
/// 奖品NFT工厂查询消息
pub enum QueryMsg {
    // 查询奖品NFT合约实例信息
    #[returns(RewardContractInstance)]
    GetRewardContractInfo { contract_addr: String },
    #[returns(RewardContractInstance)]
    GetRewardContractByType { reward_type: RewardType },
    
    // 查询支持的奖品类型
    #[returns(Vec<RewardType>)]
    GetSupportedRewardTypes {},
    #[returns(RewardTypeInfo)]
    GetRewardTypeInfo { reward_type: RewardType },
    
    // 查询工厂统计信息
    #[returns(FactoryStats)]
    GetFactoryStats {},
    #[returns(Vec<RewardContractInstance>)]
    GetRewardContractsByCreator { creator: String },
    
    // 查询奖品NFT合约实例列表
    #[returns(Vec<RewardContractInstance>)]
    ListRewardContracts {
        start_after: Option<String>,
        limit: Option<u32>,
        reward_type: Option<RewardType>,
    },
    
    // 查询工厂配置
    #[returns(FactoryConfig)]
    GetFactoryConfig {},
}

// ==================== 数据结构 ====================

#[cw_serde]
/// 奖品类型
pub enum RewardType {
    SingleReward,
    MultiReward,
    HierarchicalReward,
    CompensationReward,
    PokerReward,
}

impl<'a> PrimaryKey<'a> for RewardType {
    type Prefix = ();
    type SubPrefix = ();
    type Suffix = Self;
    type SuperSuffix = Self;

    fn key(&self) -> Vec<Key<'_>> {
        vec![Key::Ref(self.as_str().as_bytes())]
    }
}

impl KeyDeserialize for RewardType {
    type Output = Self;

    fn from_vec(value: Vec<u8>) -> StdResult<Self> {
        let s = String::from_utf8(value)?;
        match s.as_str() {
            "SingleReward" => Ok(RewardType::SingleReward),
            "MultiReward" => Ok(RewardType::MultiReward),
            "HierarchicalReward" => Ok(RewardType::HierarchicalReward),
            "CompensationReward" => Ok(RewardType::CompensationReward),
            "PokerReward" => Ok(RewardType::PokerReward),
            _ => Err(StdError::generic_err("Unknown reward type")),
        }
    }
}

impl RewardType {
    pub fn as_str(&self) -> &'static str {
        match self {
            RewardType::SingleReward => "single_reward",
            RewardType::MultiReward => "multi_reward",
            RewardType::HierarchicalReward => "hierarchical_reward",
            RewardType::CompensationReward => "compensation_reward",
            RewardType::PokerReward => "poker_reward",
        }
    }
}

#[cw_serde]
/// 奖品NFT合约配置
pub struct RewardNftConfig {
    pub name: String,
    pub symbol: String,
    pub minter: String,
    pub max_rewards: u32,
    pub reward_specific_config: RewardSpecificConfig,
}

#[cw_serde]
/// 奖品特定配置
pub enum RewardSpecificConfig {
    SingleReward {
        // 单一奖品特定配置
        reward_metadata: VotingReward,
        auto_mint: bool,
    },
    MultiReward {
        // 多奖品特定配置
        rewards: Vec<VotingReward>,
        distribution_strategy: RewardDistributionStrategy,
        batch_size: u32,
    },
    HierarchicalReward {
        // 分层奖品特定配置
        levels: Vec<RewardLevel>,
        level_rewards: Vec<Vec<VotingReward>>,
    },
    CompensationReward {
        // 补偿奖品特定配置
        base_reward: VotingReward,
        compensation_rate: u32,
        compensation_token: Option<String>,
    },
    PokerReward {
        // 扑克牌奖品特定配置
        deck_size: u32,
        reward_per_card: VotingReward,
        shuffle_rounds: u32,
    },
}

#[cw_serde]
/// 奖品等级
pub struct RewardLevel {
    pub level: u32,
    pub name: String,
    pub weight: u32,
    pub max_rewards: u32,
}

#[cw_serde]
/// 奖品合约实例
pub struct RewardContractInstance {
    pub address: String,
    pub reward_type: RewardType,
    pub creator: String,
    pub created_at: Timestamp,
    pub status: ContractStatus,
    pub config: RewardNftConfig,
    pub metadata: RewardContractMetadata,
}

#[cw_serde]
/// 合约状态
pub enum ContractStatus {
    Active,
    Paused,
    Destroyed,
}

#[cw_serde]
/// 奖品合约元数据
pub struct RewardContractMetadata {
    pub name: String,
    pub description: String,
    pub image_uri: Option<String>,
    pub external_link: Option<String>,
    pub tags: Vec<String>,
    pub session_id: String,
}

#[cw_serde]
/// 奖品类型信息
pub struct RewardTypeInfo {
    pub code_id: u64,
    pub version: String,
    pub description: String,
    pub supported_features: Vec<String>,
}

#[cw_serde]
/// 工厂配置
pub struct FactoryConfig {
    pub admin: Addr,
    pub fee_amount: Option<Uint128>,
    pub max_contracts_per_creator: Option<u32>,
    pub supported_networks: Vec<String>,
}

#[cw_serde]
/// 工厂统计信息
pub struct FactoryStats {
    pub total_contracts: u64,
    pub active_contracts: u64,
    pub paused_contracts: u64,
    pub destroyed_contracts: u64,
    pub contracts_by_type: std::collections::HashMap<String, u64>,
    pub total_creators: u64,
}

// ==================== 存储定义 ====================

const FACTORY_CONFIG: Item<FactoryConfig> = Item::new("factory_config");
const REWARD_CONTRACTS: Map<String, RewardContractInstance> = Map::new("reward_contracts");
const REWARD_TYPES: Map<RewardType, RewardTypeInfo> = Map::new("reward_types");
const CREATOR_CONTRACTS: Map<String, Vec<String>> = Map::new("creator_contracts");
// const CONTRACT_INDEX: Map<u64, String> = Map::new("contract_index"); // 暂时未使用

// ==================== 入口点 ====================

#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    _env: Env,
    _info: MessageInfo,
    msg: InstantiateMsg,
) -> StdResult<Response> {
    set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;

    let config = FactoryConfig {
        admin: deps.api.addr_validate(&msg.admin)?,
        fee_amount: msg.fee_amount,
        max_contracts_per_creator: msg.max_contracts_per_creator,
        supported_networks: msg.supported_networks,
    };

    FACTORY_CONFIG.save(deps.storage, &config)?;

    // 注册默认的奖品类型
    register_default_reward_types(deps)?;

    Ok(Response::new()
        .add_attribute("method", "instantiate")
        .add_attribute("admin", msg.admin)
        .add_attribute("fee_amount", msg.fee_amount.unwrap_or(Uint128::zero()).to_string()))
}

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: ExecuteMsg,
) -> StdResult<Response> {
    match msg {
        ExecuteMsg::CreateRewardNftContract {
            reward_type,
            config,
            session_info,
            metadata,
        } => execute_create_reward_nft_contract(deps, env, info, reward_type, config, session_info, metadata),
        ExecuteMsg::UpdateRewardContractConfig { contract_addr, config } => {
            execute_update_reward_contract_config(deps, info, contract_addr, config)
        }
        ExecuteMsg::RegisterRewardType {
            reward_type,
            contract_code_id,
            version,
            description,
            supported_features,
        } => execute_register_reward_type(deps, info, reward_type, contract_code_id, version, description, supported_features),
        ExecuteMsg::PauseRewardContract { contract_addr } => execute_pause_reward_contract(deps, info, contract_addr),
        ExecuteMsg::ResumeRewardContract { contract_addr } => execute_resume_reward_contract(deps, info, contract_addr),
        ExecuteMsg::DestroyRewardContract { contract_addr } => execute_destroy_reward_contract(deps, info, contract_addr),
        ExecuteMsg::UpdateFactoryConfig {
            fee_amount,
            max_contracts_per_creator,
            supported_networks,
        } => execute_update_factory_config(deps, info, fee_amount, max_contracts_per_creator, supported_networks),
    }
}

#[entry_point]
pub fn query(deps: Deps, _env: Env, msg: QueryMsg) -> StdResult<Binary> {
    match msg {
        QueryMsg::GetRewardContractInfo { contract_addr } => {
            let contract = REWARD_CONTRACTS.load(deps.storage, contract_addr)?;
            to_json_binary(&contract)
        }
        QueryMsg::GetRewardContractByType { reward_type } => {
            let contracts = query_reward_contracts_by_type(deps, reward_type)?;
            to_json_binary(&contracts)
        }
        QueryMsg::GetSupportedRewardTypes {} => {
            let reward_types = query_supported_reward_types(deps)?;
            to_json_binary(&reward_types)
        }
        QueryMsg::GetRewardTypeInfo { reward_type } => {
            let info = REWARD_TYPES.load(deps.storage, reward_type)?;
            to_json_binary(&info)
        }
        QueryMsg::GetFactoryStats {} => {
            let stats = query_factory_stats(deps)?;
            to_json_binary(&stats)
        }
        QueryMsg::GetRewardContractsByCreator { creator } => {
            let contracts = CREATOR_CONTRACTS.load(deps.storage, creator).unwrap_or_default();
            to_json_binary(&contracts)
        }
        QueryMsg::ListRewardContracts {
            start_after,
            limit,
            reward_type,
        } => {
            let contracts = query_list_reward_contracts(deps, start_after, limit, reward_type)?;
            to_json_binary(&contracts)
        }
        QueryMsg::GetFactoryConfig {} => {
            let config = FACTORY_CONFIG.load(deps.storage)?;
            to_json_binary(&config)
        }
    }
}

// ==================== 执行函数 ====================

fn execute_create_reward_nft_contract(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    reward_type: RewardType,
    config: RewardNftConfig,
    session_info: LotterySessionInfo,
    _metadata: RewardContractMetadata,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can create contracts"));
    }

    // 验证奖品类型是否支持
    let reward_type_info = REWARD_TYPES.load(deps.storage, reward_type.clone())?;

    // 验证配置
    validate_reward_config(&config, &reward_type)?;

    // 创建奖品NFT合约实例
    let instantiate_msg = RewardNftInstantiateMsg {
        admin: config.minter.clone(),
        name: config.name.clone(),
        symbol: config.symbol.clone(),
    };

    let instantiate_msg = WasmMsg::Instantiate {
        code_id: reward_type_info.code_id,
        msg: to_json_binary(&instantiate_msg)?,
        funds: vec![],
        admin: Some(info.sender.to_string()),
        label: format!("Reward NFT Contract - {}", reward_type.as_str()),
    };

    let instantiate_response = Response::new()
        .add_message(instantiate_msg)
        .add_attribute("method", "create_reward_nft_contract")
        .add_attribute("reward_type", reward_type.as_str())
        .add_attribute("contract_name", config.name)
        .add_attribute("max_rewards", config.max_rewards.to_string())
        .add_attribute("session_id", session_info.session_id);

    Ok(instantiate_response)
}

fn execute_update_reward_contract_config(
    deps: DepsMut,
    info: MessageInfo,
    contract_addr: String,
    config: RewardNftConfig,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can update contract config"));
    }

    // 验证合约是否存在
    let mut contract = REWARD_CONTRACTS.load(deps.storage, contract_addr.clone())?;
    
    // 更新配置
    contract.config = config;
    REWARD_CONTRACTS.save(deps.storage, contract_addr.clone(), &contract)?;

    Ok(Response::new()
        .add_attribute("method", "update_reward_contract_config")
        .add_attribute("contract_addr", contract_addr))
}

fn execute_register_reward_type(
    deps: DepsMut,
    info: MessageInfo,
    reward_type: RewardType,
    contract_code_id: u64,
    version: String,
    description: String,
    supported_features: Vec<String>,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can register reward types"));
    }

    let reward_type_info = RewardTypeInfo {
        code_id: contract_code_id,
        version,
        description,
        supported_features,
    };

    REWARD_TYPES.save(deps.storage, reward_type.clone(), &reward_type_info)?;

    Ok(Response::new()
        .add_attribute("method", "register_reward_type")
        .add_attribute("reward_type", reward_type.as_str())
        .add_attribute("code_id", contract_code_id.to_string()))
}

fn execute_pause_reward_contract(
    deps: DepsMut,
    info: MessageInfo,
    contract_addr: String,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can pause contracts"));
    }

    let mut contract = REWARD_CONTRACTS.load(deps.storage, contract_addr.clone())?;
    contract.status = ContractStatus::Paused;
    REWARD_CONTRACTS.save(deps.storage, contract_addr.clone(), &contract)?;

    Ok(Response::new()
        .add_attribute("method", "pause_reward_contract")
        .add_attribute("contract_addr", contract_addr))
}

fn execute_resume_reward_contract(
    deps: DepsMut,
    info: MessageInfo,
    contract_addr: String,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can resume contracts"));
    }

    let mut contract = REWARD_CONTRACTS.load(deps.storage, contract_addr.clone())?;
    contract.status = ContractStatus::Active;
    REWARD_CONTRACTS.save(deps.storage, contract_addr.clone(), &contract)?;

    Ok(Response::new()
        .add_attribute("method", "resume_reward_contract")
        .add_attribute("contract_addr", contract_addr))
}

fn execute_destroy_reward_contract(
    deps: DepsMut,
    info: MessageInfo,
    contract_addr: String,
) -> StdResult<Response> {
    // 验证管理员权限
    let factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can destroy contracts"));
    }

    let mut contract = REWARD_CONTRACTS.load(deps.storage, contract_addr.clone())?;
    contract.status = ContractStatus::Destroyed;
    REWARD_CONTRACTS.save(deps.storage, contract_addr.clone(), &contract)?;

    Ok(Response::new()
        .add_attribute("method", "destroy_reward_contract")
        .add_attribute("contract_addr", contract_addr))
}

fn execute_update_factory_config(
    deps: DepsMut,
    info: MessageInfo,
    fee_amount: Option<Uint128>,
    max_contracts_per_creator: Option<u32>,
    supported_networks: Option<Vec<String>>,
) -> StdResult<Response> {
    // 验证管理员权限
    let mut factory_config = FACTORY_CONFIG.load(deps.storage)?;
    if info.sender != factory_config.admin {
        return Err(StdError::generic_err("Only admin can update factory config"));
    }

    if let Some(fee) = fee_amount {
        factory_config.fee_amount = Some(fee);
    }
    if let Some(max_contracts) = max_contracts_per_creator {
        factory_config.max_contracts_per_creator = Some(max_contracts);
    }
    if let Some(networks) = supported_networks {
        factory_config.supported_networks = networks;
    }

    FACTORY_CONFIG.save(deps.storage, &factory_config)?;

    Ok(Response::new()
        .add_attribute("method", "update_factory_config"))
}

// ==================== 查询函数 ====================

fn query_reward_contracts_by_type(
    deps: Deps,
    reward_type: RewardType,
) -> StdResult<Vec<RewardContractInstance>> {
    let contracts: StdResult<Vec<RewardContractInstance>> = REWARD_CONTRACTS
        .range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .filter(|item| {
            if let Ok((_, contract)) = item {
                contract.reward_type == reward_type && contract.status == ContractStatus::Active
            } else {
                false
            }
        })
        .map(|item| item.map(|(_, contract)| contract))
        .collect();

    Ok(contracts?)
}

fn query_supported_reward_types(deps: Deps) -> StdResult<Vec<RewardType>> {
    let reward_types: StdResult<Vec<RewardType>> = REWARD_TYPES
        .keys(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .collect();
    
    Ok(reward_types?)
}

fn query_factory_stats(deps: Deps) -> StdResult<FactoryStats> {
    let mut total_contracts = 0u64;
    let mut active_contracts = 0u64;
    let mut paused_contracts = 0u64;
    let mut destroyed_contracts = 0u64;
    let mut contracts_by_type = std::collections::HashMap::new();
    let mut creators = std::collections::HashSet::new();

    for item in REWARD_CONTRACTS.range(deps.storage, None, None, cosmwasm_std::Order::Ascending) {
        let (_, contract) = item?;
        total_contracts += 1;
        creators.insert(contract.creator.clone());

        match contract.status {
            ContractStatus::Active => active_contracts += 1,
            ContractStatus::Paused => paused_contracts += 1,
            ContractStatus::Destroyed => destroyed_contracts += 1,
        }

        let type_name = contract.reward_type.as_str().to_string();
        *contracts_by_type.entry(type_name).or_insert(0) += 1;
    }

    Ok(FactoryStats {
        total_contracts,
        active_contracts,
        paused_contracts,
        destroyed_contracts,
        contracts_by_type,
        total_creators: creators.len() as u64,
    })
}

fn query_list_reward_contracts(
    deps: Deps,
    start_after: Option<String>,
    limit: Option<u32>,
    reward_type: Option<RewardType>,
) -> StdResult<Vec<RewardContractInstance>> {
    let limit = limit.unwrap_or(30).min(100) as usize;
    let mut contracts = Vec::new();

    for item in REWARD_CONTRACTS.range(deps.storage, start_after.map(|s| Bound::Exclusive((s, std::marker::PhantomData))), None, cosmwasm_std::Order::Ascending) {
        let (_, contract) = item?;
        
        if let Some(filter_type) = &reward_type {
            if contract.reward_type != *filter_type {
                continue;
            }
        }

        contracts.push(contract);
        if contracts.len() >= limit {
            break;
        }
    }

    Ok(contracts)
}

// ==================== 辅助函数 ====================

fn register_default_reward_types(deps: DepsMut) -> StdResult<()> {
    // 注册单一奖品类型
    let single_reward_info = RewardTypeInfo {
        code_id: 0, // 将在部署时设置
        version: "0.1.0".to_string(),
        description: "Single reward NFT for lottery winners".to_string(),
        supported_features: vec![
            "single_mint".to_string(),
            "metadata_management".to_string(),
            "winner_tracking".to_string(),
        ],
    };
    REWARD_TYPES.save(deps.storage, RewardType::SingleReward, &single_reward_info)?;

    // 注册多奖品类型
    let multi_reward_info = RewardTypeInfo {
        code_id: 0,
        version: "0.1.0".to_string(),
        description: "Multi reward NFT for multiple winners".to_string(),
        supported_features: vec![
            "batch_mint".to_string(),
            "distribution_strategy".to_string(),
            "multi_winner_tracking".to_string(),
        ],
    };
    REWARD_TYPES.save(deps.storage, RewardType::MultiReward, &multi_reward_info)?;

    // 注册分层奖品类型
    let hierarchical_reward_info = RewardTypeInfo {
        code_id: 0,
        version: "0.1.0".to_string(),
        description: "Hierarchical reward NFT for different levels".to_string(),
        supported_features: vec![
            "level_management".to_string(),
            "hierarchical_mint".to_string(),
            "level_tracking".to_string(),
        ],
    };
    REWARD_TYPES.save(deps.storage, RewardType::HierarchicalReward, &hierarchical_reward_info)?;

    // 注册补偿奖品类型
    let compensation_reward_info = RewardTypeInfo {
        code_id: 0,
        version: "0.1.0".to_string(),
        description: "Compensation reward NFT for fairness".to_string(),
        supported_features: vec![
            "compensation_mechanism".to_string(),
            "base_reward_mint".to_string(),
            "compensation_tracking".to_string(),
        ],
    };
    REWARD_TYPES.save(deps.storage, RewardType::CompensationReward, &compensation_reward_info)?;

    // 注册扑克牌奖品类型
    let poker_reward_info = RewardTypeInfo {
        code_id: 0,
        version: "0.1.0".to_string(),
        description: "Poker reward NFT for card-based allocation".to_string(),
        supported_features: vec![
            "poker_shuffle".to_string(),
            "card_based_mint".to_string(),
            "shuffle_tracking".to_string(),
        ],
    };
    REWARD_TYPES.save(deps.storage, RewardType::PokerReward, &poker_reward_info)?;

    Ok(())
}

fn validate_reward_config(config: &RewardNftConfig, reward_type: &RewardType) -> StdResult<()> {
    // 验证基本配置
    if config.name.is_empty() {
        return Err(StdError::generic_err("Contract name cannot be empty"));
    }
    if config.symbol.is_empty() {
        return Err(StdError::generic_err("Contract symbol cannot be empty"));
    }
    if config.max_rewards == 0 {
        return Err(StdError::generic_err("Max rewards must be greater than 0"));
    }

    // 验证奖品特定配置
    match (&config.reward_specific_config, reward_type) {
        (RewardSpecificConfig::SingleReward { .. }, RewardType::SingleReward) => Ok(()),
        (RewardSpecificConfig::MultiReward { rewards, .. }, RewardType::MultiReward) => {
            if rewards.is_empty() {
                return Err(StdError::generic_err("Multi reward requires at least one reward"));
            }
            Ok(())
        }
        (RewardSpecificConfig::HierarchicalReward { levels, .. }, RewardType::HierarchicalReward) => {
            if levels.is_empty() {
                return Err(StdError::generic_err("Hierarchical reward requires at least one level"));
            }
            Ok(())
        }
        (RewardSpecificConfig::CompensationReward { .. }, RewardType::CompensationReward) => Ok(()),
        (RewardSpecificConfig::PokerReward { deck_size, .. }, RewardType::PokerReward) => {
            if *deck_size == 0 {
                return Err(StdError::generic_err("Poker reward requires deck size greater than 0"));
            }
            Ok(())
        }
        _ => Err(StdError::generic_err("Reward specific config does not match reward type")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmwasm_std::testing::{mock_dependencies, mock_env, mock_info};
    use cosmwasm_std::{coins, from_json};

    #[test]
    fn test_instantiate() {
        let mut deps = mock_dependencies();
        let env = mock_env();
        let info = mock_info("creator", &coins(1000, "token"));

        let msg = InstantiateMsg {
            admin: "creator".to_string(),
            fee_amount: Some(Uint128::new(1000)),
            max_contracts_per_creator: Some(10),
            supported_networks: vec!["neutron-1".to_string()],
        };

        let res = instantiate(deps.as_mut(), env, info, msg).unwrap();
        assert_eq!(res.attributes.len(), 3);
    }

    #[test]
    fn test_create_single_reward_contract() {
        let mut deps = mock_dependencies();
        let env = mock_env();
        let info = mock_info("admin", &[]);

        // 先实例化
        let instantiate_msg = InstantiateMsg {
            admin: "admin".to_string(),
            fee_amount: None,
            max_contracts_per_creator: None,
            supported_networks: vec![],
        };
        instantiate(deps.as_mut(), env.clone(), mock_info("admin", &[]), instantiate_msg).unwrap();

        // 创建单一奖品NFT合约
        let create_msg = ExecuteMsg::CreateRewardNftContract {
            reward_type: RewardType::SingleReward,
            config: RewardNftConfig {
                name: "Single Reward NFT".to_string(),
                symbol: "SINGLE".to_string(),
                minter: "admin".to_string(),
                max_rewards: 100,
                reward_specific_config: RewardSpecificConfig::SingleReward {
                    reward_metadata: VotingReward {
                        name: "Winner NFT".to_string(),
                        description: "A special NFT for the winner".to_string(),
                        image_uri: None,
                        external_link: None,
                        attributes: None,
                        background_color: None,
                        animation_url: None,
                        youtube_url: None,
                    },
                    auto_mint: true,
                },
            },
            session_info: LotterySessionInfo {
                session_id: "session1".to_string(),
                title: "Test Session".to_string(),
                description: "Test description".to_string(),
                creator: "admin".to_string(),
                created_at: env.block.time,
                total_rewards: 1,
                minted_rewards: 0,
            },
            metadata: RewardContractMetadata {
                name: "Test Reward Contract".to_string(),
                description: "Test reward contract".to_string(),
                image_uri: None,
                external_link: None,
                tags: vec!["test".to_string()],
                session_id: "session1".to_string(),
            },
        };

        let res = execute(deps.as_mut(), env, info, create_msg).unwrap();
        assert_eq!(res.attributes[0].value, "create_reward_nft_contract");
    }

    #[test]
    fn test_get_factory_stats() {
        let mut deps = mock_dependencies();
        let env = mock_env();

        // 实例化
        let instantiate_msg = InstantiateMsg {
            admin: "admin".to_string(),
            fee_amount: None,
            max_contracts_per_creator: None,
            supported_networks: vec![],
        };
        instantiate(deps.as_mut(), env.clone(), mock_info("admin", &[]), instantiate_msg).unwrap();

        // 查询统计信息
        let msg = QueryMsg::GetFactoryStats {};
        let res = query(deps.as_ref(), env, msg).unwrap();
        let stats: FactoryStats = from_json(res).unwrap();
        
        assert_eq!(stats.total_contracts, 0);
        assert_eq!(stats.active_contracts, 0);
        assert_eq!(stats.total_creators, 0);
    }
}
